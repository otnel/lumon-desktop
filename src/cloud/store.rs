//! The owner's online products live only in the authenticated session. They
//! must not become a second, locally published copy in the Cliente catalog.
use super::{
    CloudEvent, State, http_client, media_url, new_client_request_id, owner_cloud_id, send_event,
    trpc_mutate_value, trpc_query,
};
use crate::merchant::MerchantProduct;
use crate::toasts::{self, ToastKind};
use serde_json::{Value, json};
use std::thread;

#[derive(Default)]
pub struct Catalog {
    pub items: Vec<Record>,
    pub cursor: Option<String>,
    pub loading: bool,
    pub failed: bool,
    pub more: bool,
    pub saving: bool,
    next_key: u32,
}

pub struct Record {
    pub id: String,
    pub item: MerchantProduct,
}

pub struct Target {
    business: String,
    id: Option<String>,
    request: String,
}

impl Target {
    pub fn new(business: &str, id: Option<String>) -> Self {
        Self {
            business: business.to_owned(),
            id,
            request: new_client_request_id(),
        }
    }
}

pub enum Event {
    Page {
        business: String,
        cursor: Option<String>,
        result: Option<Page>,
    },
    Saved {
        business: String,
        request: String,
        result: Result<Record, &'static str>,
    },
}

pub struct Page {
    items: Vec<Record>,
    cursor: Option<String>,
}

fn read_product(item: &Value, business: &str, base: &str) -> Option<Record> {
    if item.pointer("/seller/id")?.as_str()? != business {
        return None;
    }
    let id = item.get("id")?.as_str()?.trim();
    let name = item.get("title")?.as_str()?.trim();
    let price = item.get("priceMinor")?.as_i64()?;
    if id.is_empty() || name.is_empty() || price < 0 {
        return None;
    }
    let availability = item.get("availability")?;
    let inventory = availability.get("inventory");
    let tracked = inventory
        .and_then(|v| v.get("trackInventory"))
        .and_then(Value::as_bool)
        .unwrap_or_else(|| availability.get("quantity").is_some_and(Value::is_u64));
    let stock = inventory
        .and_then(|v| v.get("stockQuantity"))
        .or_else(|| availability.get("quantity"))
        .and_then(Value::as_u64);
    if tracked && stock.is_none() {
        return None;
    }
    let active = item.get("status")?.as_str()? == "ACTIVE";
    let hidden = item
        .get("hiddenFromPublic")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let string = |field: &str| {
        item.get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Some(Record {
        id: id.to_owned(),
        item: MerchantProduct {
            id: 0,
            business_idx: usize::MAX,
            name: name.to_owned(),
            description: string("description"),
            category: string("categoryName"),
            price,
            available: active && !hidden,
            sku: string("sku"),
            track_stock: tracked,
            stock: stock.unwrap_or_default().min(1_000_000) as u32,
            featured: item
                .get("isFeatured")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            image_url: media_url(base, &string("imageUrl")).unwrap_or_default(),
        },
    })
}

fn read_page(data: Value, business: &str, base: &str) -> Option<Page> {
    let rows = data.get("items")?.as_array()?;
    let items = rows
        .iter()
        .map(|row| read_product(row, business, base))
        .collect::<Option<_>>()?;
    let cursor = data
        .get("nextCursor")
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .map(str::to_owned);
    Some(Page { items, cursor })
}

pub fn request_page(s: &mut State, more: bool) -> bool {
    let store = &s.cloud.store;
    if !s.cloud.enabled || store.loading || store.saving {
        return false;
    }
    let Some(business) = owner_cloud_id(s).map(str::to_owned) else {
        return false;
    };
    let Some(token) = s.cloud.token.clone() else {
        return false;
    };
    let cursor = if more {
        let Some(cursor) = &store.cursor else {
            return false;
        };
        Some(cursor.clone())
    } else {
        None
    };
    let mut input = json!({
        "businessId": business, "status": ["ACTIVE", "DRAFT"],
        "limit": 50, "sort": "newest", "sortDirection": "desc"
    });
    if let Some(cursor) = &cursor {
        input["cursor"] = json!(cursor);
    }
    let base = s.cloud.base_url.clone();
    let tx = s.cloud.tx.clone();
    s.cloud.store.loading = true;
    s.cloud.store.failed = false;
    s.cloud.store.more = more;
    thread::spawn(move || {
        let client = http_client().ok();
        let result = client
            .as_ref()
            .and_then(|client| {
                trpc_query(client, &base, Some(&token), "products.list", Some(&input)).ok()
            })
            .and_then(|page| read_page(page, &business, &base));
        let urls: Vec<_> = result
            .iter()
            .flat_map(|page| &page.items)
            .map(|row| row.item.image_url.clone())
            .filter(|url| !url.is_empty())
            .collect();
        send_event(
            &tx,
            CloudEvent::Store(Event::Page {
                business,
                cursor,
                result,
            }),
        );
        if let Some(client) = client {
            super::download_images(&client, &base, Some(&token), &tx, &urls, 50);
        }
    });
    true
}

impl Catalog {
    fn merge(&mut self, owner: usize, mut row: Record, first: bool) {
        row.item.business_idx = owner;
        if let Some(old) = self.items.iter_mut().find(|old| old.id == row.id) {
            row.item.id = old.item.id;
            *old = row;
        } else {
            self.next_key += 1;
            row.item.id = self.next_key;
            if first {
                self.items.insert(0, row);
            } else {
                self.items.push(row);
            }
        }
    }

    fn apply_page(&mut self, owner: usize, cursor: Option<String>, result: Option<Page>) {
        self.loading = false;
        let Some(page) = result else {
            self.failed = true;
            return;
        };
        if cursor.is_none() {
            self.items.clear();
        }
        for row in page.items {
            self.merge(owner, row, false);
        }
        self.cursor = page.cursor.filter(|next| Some(next) != cursor.as_ref());
        self.failed = false;
    }
}

// Only send edited fields. Product cards omit several values from the detail
// endpoint, such as the current SKU, featured flag, galleries and options.
fn payload(target: &Target, product: &MerchantProduct, old: Option<&MerchantProduct>) -> Value {
    let mut input = json!({ "businessId": target.business });
    if let Some(id) = &target.id {
        input["id"] = json!(id);
    } else {
        input["clientRequestId"] = json!(target.request);
        input["status"] = json!(if product.available { "ACTIVE" } else { "DRAFT" });
        input["sku"] = json!(product.sku);
        input["isFeatured"] = json!(product.featured);
    }
    if old.is_none_or(|o| o.name != product.name) {
        input["name"] = json!(product.name);
    }
    if old.is_none_or(|o| o.price != product.price) {
        input["priceMinor"] = json!(product.price);
    }
    if old.is_none_or(|o| o.description != product.description) {
        input["description"] = json!(product.description);
    }
    if let Some(old) = old
        && product.available != old.available
    {
        input["hiddenFromPublic"] = json!(!product.available);
        if product.available {
            input["status"] = json!("ACTIVE");
        }
    }
    if old.is_none_or(|o| o.track_stock != product.track_stock) {
        input["trackInventory"] = json!(product.track_stock);
    }
    if product.track_stock && old.is_none_or(|o| o.stock != product.stock || !o.track_stock) {
        input["stockQuantity"] = json!(product.stock);
    }
    if old.is_none_or(|o| o.image_url != product.image_url) {
        if !product.image_url.is_empty() {
            input["imageUrl"] = json!(product.image_url);
        } else if old.is_some() {
            input["imageUrl"] = Value::Null;
        }
    }
    input
}

fn message(status: u16) -> &'static str {
    match status {
        401 => "Tu sesión venció. Vuelve a iniciar sesión.",
        403 => "Tu cuenta no permite este cambio. Revisa los permisos del negocio.",
        404 => "Este producto ya no está disponible. Actualiza el catálogo.",
        400 | 422 => "Revisa el nombre, el precio y el enlace de la foto.",
        409 => "El producto cambió. Actualiza el catálogo antes de volver a editarlo.",
        429 => "Espera unos segundos y vuelve a guardar.",
        _ => "No pudimos confirmar el cambio. Revisa la conexión y vuelve a guardar.",
    }
}

pub fn save(s: &mut State, product: MerchantProduct) -> Result<(), &'static str> {
    if s.cloud.store.saving {
        return Ok(());
    }
    if s.cloud.store.loading {
        return Err("Espera a que termine de cargar el catálogo y vuelve a guardar.");
    }
    let Some(target) = s.merchant.draft.as_ref().and_then(|d| d.online.as_ref()) else {
        return Err("Vuelve a abrir el producto.");
    };
    let business = target.business.clone();
    let request = target.request.clone();
    if !s.cloud.enabled
        || owner_cloud_id(s) != Some(&business)
        || crate::merchant::owned_business_index(s) != Some(product.business_idx)
    {
        return Err("Vuelve a entrar al negocio antes de guardar.");
    }
    let Some(token) = s.cloud.token.clone() else {
        return Err(message(401));
    };
    let old = if let Some(id) = &target.id {
        Some(
            &s.cloud
                .store
                .items
                .iter()
                .find(|row| &row.id == id)
                .ok_or(message(404))?
                .item,
        )
    } else {
        None
    };
    let input = payload(target, &product, old);
    if old.is_some() && input.as_object().is_some_and(|fields| fields.len() == 2) {
        s.merchant.draft = None;
        return Ok(());
    }
    let id = target.id.clone();
    let procedure = if id.is_some() {
        "products.update"
    } else {
        "products.create"
    };
    let base = s.cloud.base_url.clone();
    let tx = s.cloud.tx.clone();
    s.cloud.store.saving = true;
    thread::spawn(move || {
        let result = http_client().map_err(|_| message(0)).and_then(|client| {
            let data = trpc_mutate_value(&client, &base, Some(&token), procedure, Some(&input))
                .map_err(|(status, _)| message(status))?;
            read_product(&data, &business, &base)
                .filter(|row| id.as_ref().is_none_or(|id| *id == row.id))
                .ok_or(message(0))
        });
        send_event(
            &tx,
            CloudEvent::Store(Event::Saved {
                business,
                request,
                result,
            }),
        );
    });
    Ok(())
}

pub fn apply(s: &mut State, tx: &mut rune::Tx, event: Event) {
    let Some(owner) = crate::merchant::owned_business_index(s) else {
        return;
    };
    match event {
        Event::Page {
            business,
            cursor,
            result,
        } if owner_cloud_id(s) == Some(&business) => {
            s.cloud.store.apply_page(owner, cursor, result);
        }
        Event::Saved {
            business,
            request,
            result,
        } if owner_cloud_id(s) == Some(&business) => {
            s.cloud.store.saving = false;
            let same_form = s
                .merchant
                .draft
                .as_ref()
                .and_then(|d| d.online.as_ref())
                .is_some_and(|target| target.request == request);
            match result {
                Ok(row) => {
                    let visible = row.item.available;
                    let create = !s.cloud.store.items.iter().any(|old| old.id == row.id);
                    s.cloud.store.merge(owner, row, true);
                    if same_form {
                        s.merchant.draft = None;
                        if create {
                            crate::merchant::reset_product_filters(s);
                            tx.scroll_to_instant("merchant-catalog-scroll", 0.0, 0.0);
                        }
                    }
                    let copy = if visible {
                        "Producto guardado en la tienda"
                    } else {
                        "Producto guardado. Está oculto para los clientes."
                    };
                    toasts::push(s, tx, copy, ToastKind::Success);
                }
                Err(reason) if same_form => {
                    if let Some(draft) = &mut s.merchant.draft {
                        draft.error = Some(reason.into());
                    }
                }
                Err(reason) => toasts::push(s, tx, reason, ToastKind::Error),
            }
        }
        _ => {}
    }
}
