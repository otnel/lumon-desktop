//! Merchant catalog management.
//!
//! Signed-in Negocio accounts create their own local business and manage its
//! catalog (add, edit, hide/show and remove products and categories). Local
//! businesses and available products are synced into the runtime catalog so
//! Cliente can discover, open and buy them in the same flow as the bundled
//! snapshot. Local data persists in the prefs file.

use rune::{
    El, ScrollSpec, SurfaceFit, TextEdit, col, el, icon, row, text,
};

use crate::Role;
use crate::State;
use crate::catalog;
use crate::home::format_price;
use crate::icons::{
    ACTIVITY_ICON, BANKNOTE_ICON, CHECK_ICON, CLOCK_ICON, CUSTOMERS_ICON, EDIT_ICON,
    MAP_PIN_ICON, ORDERS_ICON, PLUS_ICON, PRODUCTS_ICON, REPEAT_ICON, STAR_ICON, STORE_ICON,
    TAG_ICON, TRASH_ICON,
};
use crate::location;
use crate::merchant_ui::{self, Metric, Tone};
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

#[derive(Clone, Debug, PartialEq)]
pub struct LocalBusiness {
    pub id: u32,
    pub owner_email: String,
    pub cloud_id: Option<String>,
    pub name: String,
    pub category: String,
    pub address: String,
    pub prep_minutes: u32,
    pub paused: bool,
    pub rating_avg: f32,
    pub rating_count: u32,
    pub lat: f32,
    pub lng: f32,
    pub image_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromoKind {
    Percent,
    Fixed,
    FreeDelivery,
}

impl PromoKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Percent => "Porcentaje",
            Self::Fixed => "Monto fijo",
            Self::FreeDelivery => "Envío gratis",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Fixed => "fixed",
            Self::FreeDelivery => "free_delivery",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "percent" => Some(Self::Percent),
            "fixed" => Some(Self::Fixed),
            "free_delivery" => Some(Self::FreeDelivery),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerchantPromotion {
    pub id: u32,
    pub business_idx: usize,
    pub code: String,
    pub kind: PromoKind,
    pub value: i64,
    pub min_order: i64,
    pub active: bool,
}

pub struct PromoDraft {
    pub editing: Option<u32>,
    pub business_idx: usize,
    pub code: TextEdit,
    pub kind: PromoKind,
    pub value: TextEdit,
    pub min_order: TextEdit,
    pub active: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayHours {
    pub business_idx: usize,
    pub day: u8,
    pub open: bool,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamRole {
    Owner,
    Manager,
    Staff,
}

impl TeamRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Propietario",
            Self::Manager => "Gerente",
            Self::Staff => "Personal",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Manager => "manager",
            Self::Staff => "staff",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "owner" => Some(Self::Owner),
            "manager" => Some(Self::Manager),
            "staff" => Some(Self::Staff),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamMember {
    pub id: u32,
    pub business_idx: usize,
    pub name: String,
    pub role: TeamRole,
    pub active: bool,
}

pub struct HoursDraft {
    pub business_idx: usize,
    pub day: u8,
    pub from: TextEdit,
    pub to: TextEdit,
    pub error: Option<String>,
}

pub struct TeamDraft {
    pub business_idx: usize,
    pub name: TextEdit,
    pub role: TeamRole,
    pub error: Option<String>,
}

impl Default for TeamDraft {
    fn default() -> Self {
        Self {
            business_idx: usize::MAX,
            name: TextEdit::default(),
            role: TeamRole::Staff,
            error: None,
        }
    }
}

pub const WEEKDAYS: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
];

#[derive(Default)]
pub struct BusinessDraft {
    pub name: TextEdit,
    pub category: TextEdit,
    pub address: TextEdit,
    pub lat: TextEdit,
    pub lng: TextEdit,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerchantProduct {
    pub id: u32,
    pub business_idx: usize,
    pub name: String,
    pub description: String,
    pub category: String,
    pub price: i64,
    pub available: bool,
    pub sku: String,
    pub track_stock: bool,
    pub stock: u32,
    pub featured: bool,
    pub image_url: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProductFilter {
    #[default]
    All,
    Available,
    SoldOut,
    Hidden,
}

impl MerchantProduct {
    pub fn visibility(&self) -> ProductFilter {
        if !self.available {
            ProductFilter::Hidden
        } else if self.track_stock && self.stock == 0 {
            ProductFilter::SoldOut
        } else {
            ProductFilter::Available
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerchantCategory {
    pub id: u32,
    pub business_idx: usize,
    pub name: String,
}

pub struct CategoryDraft {
    pub editing: Option<u32>,
    pub business_idx: usize,
    pub name: TextEdit,
    pub error: Option<String>,
}

pub struct ProductDraft {
    pub online: Option<crate::cloud::store::Target>,
    pub editing: Option<u32>,
    pub business_idx: usize,
    pub name: TextEdit,
    pub description: TextEdit,
    pub category: TextEdit,
    pub price: TextEdit,
    pub sku: TextEdit,
    pub track_stock: bool,
    pub stock: TextEdit,
    pub featured: bool,
    pub image_url: TextEdit,
    pub available: bool,
    pub error: Option<String>,
}

pub struct MerchantState {
    pub products: Vec<MerchantProduct>,
    pub next_id: u32,
    pub draft: Option<ProductDraft>,
    pub local_businesses: Vec<LocalBusiness>,
    pub next_business_id: u32,
    pub business_draft: BusinessDraft,
    pub editing_business: Option<usize>,
    pub business_edit_open: bool,
    pub promotions: Vec<MerchantPromotion>,
    pub next_promo_id: u32,
    pub promo_draft: Option<PromoDraft>,
    pub hours: Vec<DayHours>,
    pub hours_draft: Option<HoursDraft>,
    pub team: Vec<TeamMember>,
    pub next_team_id: u32,
    pub team_draft: Option<TeamDraft>,
    pub order_stages: Vec<(String, u8)>,
    pub order_filter: usize,
    pub categories: Vec<MerchantCategory>,
    pub next_category_id: u32,
    pub category_draft: Option<CategoryDraft>,
    pub map_center: Option<(f32, f32)>,
    pub map_zoom: u8,
    pub map_pan: (f32, f32),
    pub map_drag_start: Option<(f64, f64)>,
    pub finding_address: Option<String>,
    pub pending_delete: Option<u32>,
}

impl Default for MerchantState {
    fn default() -> Self {
        Self {
            products: Vec::new(),
            next_id: 1,
            draft: None,
            local_businesses: Vec::new(),
            next_business_id: 1,
            business_draft: BusinessDraft {
                name: TextEdit::default(),
                category: TextEdit::new("Comercios locales"),
                address: TextEdit::default(),
                lat: TextEdit::default(),
                lng: TextEdit::default(),
                error: None,
            },
            editing_business: None,
            business_edit_open: false,
            promotions: Vec::new(),
            next_promo_id: 1,
            promo_draft: None,
            hours: Vec::new(),
            hours_draft: None,
            team: Vec::new(),
            next_team_id: 1,
            team_draft: None,
            order_stages: Vec::new(),
            order_filter: 0,
            categories: Vec::new(),
            next_category_id: 1,
            category_draft: None,
            map_center: None,
            map_zoom: 15,
            map_pan: (0.0, 0.0),
            map_drag_start: None,
            finding_address: None,
            pending_delete: None,
        }
    }
}

/// The signed-in Negocio account's own business index in the unified
/// catalog (bundled snapshot followed by local businesses). `None` in
/// pre-auth/headless scenes or when the account has not created a business.
pub fn owned_business_index(s: &State) -> Option<usize> {
    let account = s.account.as_ref()?;
    if s.role != Role::Negocio || account.role != Role::Negocio || account.email.trim().is_empty() {
        return None;
    }
    s.merchant
        .local_businesses
        .iter()
        .enumerate()
        .filter(|(_, b)| b.owner_email == account.email)
        .max_by_key(|(_, b)| b.cloud_id.is_some())
        .map(|(pos, _)| pos)
        .map(|pos| catalog::business_base() + pos)
}

/// Never infer ownership from a public name or a persisted selection.
pub fn owns_product(s: &State, index: usize) -> bool {
    let Some(owner) = owned_business_index(s) else { return false; };
    index.checked_sub(catalog::product_base())
        .and_then(|i| s.local_product_ids.get(i))
        .is_some_and(|id| s.merchant.products.iter().any(|p| p.id == *id && p.business_idx == owner))
}

pub fn clear_workspace(state: &mut State) {
    close_edit_business(state);
    state.merchant.draft = None;
    state.merchant.hours_draft = None;
    state.merchant.promo_draft = None;
    state.merchant.category_draft = None;
    state.merchant.team_draft = None;
    state.merchant.order_filter = 0;
    state.merchant.pending_delete = None;
}

/// Push the local merchant overlay into the runtime catalog. Cliente
/// surfaces read the same unified catalog indices.
pub fn sync_catalog(state: &mut State) {
    let mut ids = Vec::new();
    let businesses: Vec<catalog::LocalBusinessInput> = state
        .merchant
        .local_businesses
        .iter()
        .map(|b| {
            let (lat, lng) = if b.lat.is_finite() && b.lng.is_finite()
                && (-90.0..=90.0).contains(&b.lat) && (-180.0..=180.0).contains(&b.lng)
            {
                (b.lat, b.lng)
            } else {
                (0.0, 0.0)
            };
            catalog::LocalBusinessInput {
                name: b.name.clone(),
                category: b.category.clone(),
                address: b.address.clone(),
                prep_minutes: b.prep_minutes,
                rating_avg: b.rating_avg,
                rating_count: b.rating_count,
                is_open: Some(!b.paused),
                image_url: if b.image_url.is_empty() {
                    None
                } else {
                    Some(b.image_url.clone())
                },
                lat,
                lng,
            }
        })
        .collect();
    let mut products: Vec<catalog::LocalProductInput> = Vec::new();
    for p in &state.merchant.products {
        if p.visibility() != ProductFilter::Available {
            continue;
        }
        let business_base = catalog::business_base();
        let business_name = if p.business_idx < business_base {
            match catalog::businesses().get(p.business_idx) {
                Some(business) => business.name.to_string(),
                None => continue,
            }
        } else {
            let local_idx = p.business_idx - business_base;
            match state.merchant.local_businesses.get(local_idx) {
                Some(b) => b.name.clone(),
                None => continue,
            }
        };
        ids.push(p.id);
        products.push(catalog::LocalProductInput {
            name: p.name.clone(),
            description: p.description.clone(),
            price: p.price,
            business: business_name,
            category: p.category.clone(),
            image_url: if p.image_url.is_empty() {
                None
            } else {
                Some(p.image_url.clone())
            },
        });
    }
    // Availability and stock change the position of later published products.
    // Resolve their merchant IDs before replacing the old slice.
    let base = catalog::product_base();
    let previous = std::mem::replace(&mut state.local_product_ids, ids);
    let positions: std::collections::HashMap<_, _> = state
        .local_product_ids
        .iter()
        .enumerate()
        .map(|(i, &id)| (id, base + i))
        .collect();
    let remap = |idx: &mut usize| {
        if *idx < base {
            return true;
        }
        let Some(&next) = previous.get(*idx - base).and_then(|id| positions.get(id)) else {
            return false;
        };
        *idx = next;
        true
    };
    state.favorites.retain_mut(remap);
    state.migrate_favorites_to_ids();
    state.recent.retain_mut(remap);
    state.cart.retain_mut(|item| remap(&mut item.product_idx));
    if let Some(view) = state.product_view.as_mut()
        && !remap(&mut view.idx)
    {
        state.product_view = None;
    }
    for order in state
        .orders
        .iter_mut()
        .chain(state.flow.iter_mut().filter_map(|f| f.order.as_mut()))
    {
        for item in &mut order.items {
            if !remap(&mut item.product_idx) {
                item.product_idx = usize::MAX;
            }
        }
    }
    catalog::set_local(&businesses, &products);
}

/// Create the signed-in Negocio account's own local business.
pub fn create_business(state: &mut State) {
    let Some(owner) = state.account.as_ref()
        .filter(|a| state.role == Role::Negocio && a.role == Role::Negocio && !a.email.trim().is_empty())
        .map(|a| a.email.clone()) else { return; };
    if state.merchant.finding_address.is_some() || state.cloud.merchant_loading || state.cloud.merchant_failed {
        return;
    }
    if let Some(pos) = state.merchant.editing_business
        && owned_business_index(state) != Some(catalog::business_base() + pos) {
        return;
    }
    let name = state.merchant.business_draft.name.text.trim().to_string();
    if name.is_empty() {
        state.merchant.business_draft.error =
            Some("Ingresa el nombre de tu negocio.".to_string());
        return;
    }
    if name.chars().count() > 60 {
        state.merchant.business_draft.error =
            Some("El nombre admite hasta 60 caracteres.".to_string());
        return;
    }
    let category = state.merchant.business_draft.category.text.trim().to_string();
    let category = if category.is_empty() {
        "Comercios locales".to_string()
    } else {
        category
    };
    if category.chars().count() > 40 {
        state.merchant.business_draft.error =
            Some("La categoría admite hasta 40 caracteres.".to_string());
        return;
    }
    let address = state.merchant.business_draft.address.text.trim().to_string();
    if address.chars().count() > 100 {
        state.merchant.business_draft.error =
            Some("La dirección admite hasta 100 caracteres.".to_string());
        return;
    }
    let Some((lat, lng)) = location::business_point(state) else {
        state.merchant.business_draft.error = Some("Busca la dirección o elige un punto en el mapa.".into());
        return;
    };
    state.disclosure.business_coordinates = false;
    if let Some(pos) = state.merchant.editing_business {
        if let Some(business) = state.merchant.local_businesses.get_mut(pos) {
            business.name = name;
            business.category = category;
            business.address = address;
            business.lat = lat;
            business.lng = lng;
        }
        state.merchant.editing_business = None;
        state.merchant.business_edit_open = false;
        state.merchant.map_center = Some((lat, lng));
        state.merchant.map_pan = (0.0, 0.0);
        state.merchant.business_draft = BusinessDraft {
            name: TextEdit::default(),
            category: TextEdit::new("Comercios locales"),
            address: TextEdit::default(),
            lat: TextEdit::default(),
            lng: TextEdit::default(),
            error: None,
        };
        sync_catalog(state);
        crate::cloud::push_business_update(state);
        return;
    }
    if state.merchant.local_businesses.len() >= 32 {
        state.merchant.business_draft.error =
            Some("Se alcanzó el máximo local de 32 negocios.".to_string());
        return;
    }
    if state
        .merchant
        .local_businesses
        .iter()
        .any(|b| b.owner_email == owner)
    {
        state.merchant.business_draft.error =
            Some("Tu cuenta ya tiene un negocio registrado.".to_string());
        return;
    }
    let id = state.merchant.next_business_id.max(1);
    state.merchant.next_business_id = id + 1;
    state.merchant.local_businesses.push(LocalBusiness {
        id,
        owner_email: owner,
        cloud_id: None,
        name,
        category,
        address,
        prep_minutes: 25,
        paused: false,
        rating_avg: 0.0,
        rating_count: 0,
        lat,
        lng,
        image_url: String::new(),
    });
    let pos = state.merchant.local_businesses.len() - 1;
    ensure_hours(state, catalog::business_base() + pos);
    state.merchant.map_center = Some((lat, lng));
    state.merchant.map_pan = (0.0, 0.0);
    state.merchant.business_draft = BusinessDraft {
        name: TextEdit::default(),
        category: TextEdit::new("Comercios locales"),
        address: TextEdit::default(),
        lat: TextEdit::default(),
        lng: TextEdit::default(),
        error: None,
    };
    sync_catalog(state);
}

pub fn open_edit_business(state: &mut State) {
    let Some(idx) = owned_business_index(state) else {
        return;
    };
    let Some(pos) = idx.checked_sub(catalog::business_base()) else {
        return;
    };
    let Some(b) = state.merchant.local_businesses.get(pos).cloned() else {
        return;
    };
    state.merchant.business_draft = BusinessDraft {
        name: TextEdit::new(b.name),
        category: TextEdit::new(b.category),
        address: TextEdit::new(b.address),
        lat: TextEdit::new(format!("{:.6}", b.lat)),
        lng: TextEdit::new(format!("{:.6}", b.lng)),
        error: None,
    };
    state.merchant.editing_business = Some(pos);
    state.merchant.business_edit_open = true;
    state.merchant.map_center = location::valid_coords(b.lat, b.lng).then_some((b.lat, b.lng));
    state.merchant.map_zoom = 15;
    state.merchant.map_pan = (0.0, 0.0);
}

pub fn close_edit_business(state: &mut State) {
    state.merchant.finding_address = None;
    state.disclosure.business_coordinates = false;
    state.merchant.editing_business = None;
    state.merchant.business_edit_open = false;
    state.merchant.map_center = None;
    state.merchant.map_zoom = 15;
    state.merchant.map_pan = (0.0, 0.0);
    state.merchant.map_drag_start = None;
    state.merchant.business_draft = BusinessDraft {
        name: TextEdit::default(),
        category: TextEdit::new("Comercios locales"),
        address: TextEdit::default(),
        lat: TextEdit::default(),
        lng: TextEdit::default(),
        error: None,
    };
}

pub fn toggle_business_paused(state: &mut State) {
    let Some(idx) = owned_business_index(state) else {
        return;
    };
    let Some(pos) = idx.checked_sub(catalog::business_base()) else {
        return;
    };
    if let Some(b) = state.merchant.local_businesses.get_mut(pos) {
        b.paused = !b.paused;
        sync_catalog(state);
    }
}

pub fn business_paused(state: &State) -> bool {
    owned_business_index(state)
        .and_then(|idx| idx.checked_sub(catalog::business_base()))
        .and_then(|pos| state.merchant.local_businesses.get(pos))
        .is_some_and(|b| b.paused)
}

pub fn reset_product_filters(s: &mut State) {
    s.disclosure.product_query.replace_text("");
    s.disclosure.product_page = None;
    s.disclosure.product_filter = ProductFilter::All;
    cancel_delete(s);
}

pub fn online_catalog(s: &State) -> bool {
    !s.disclosure.local_catalog && crate::cloud::owner_cloud_id(s).is_some()
}

pub fn products_for(s: &State, owner: usize, online: bool) -> Vec<&MerchantProduct> {
    if online {
        s.cloud.store.items.iter().map(|row| &row.item)
            .filter(|item| item.business_idx == owner).collect()
    } else {
        s.merchant.products.iter().filter(|item| item.business_idx == owner).collect()
    }
}

pub fn open_new(state: &mut State, business_idx: usize) {
    if owned_business_index(state) != Some(business_idx) { return; }
    state.disclosure.product_details = false;
    cancel_delete(state);
    let category = state.merchant.products.iter()
        .find(|p| p.business_idx == business_idx)
        .map(|p| p.category.clone())
        .unwrap_or_else(|| "Varios".to_string());
    let online = online_catalog(state);
    state.merchant.draft = Some(ProductDraft {
        online: crate::cloud::owner_cloud_id(state).filter(|_| online)
            .map(|id| crate::cloud::store::Target::new(id, None)),
        editing: None,
        business_idx,
        name: TextEdit::default(),
        description: TextEdit::default(),
        category: TextEdit::new(category),
        price: TextEdit::default(),
        sku: TextEdit::default(),
        track_stock: false,
        stock: TextEdit::new("0"),
        featured: false,
        image_url: TextEdit::default(),
        available: !online,
        error: None,
    });
}

pub fn edit_product(state: &mut State, id: u32, online: bool) {
    if !online {
        open_edit(state, id);
        return;
    }
    let Some(business) = crate::cloud::owner_cloud_id(state) else { return };
    let Some(record) = state.cloud.store.items.iter().find(|row| row.item.id == id) else { return };
    let target = crate::cloud::store::Target::new(business, Some(record.id.clone()));
    let item = record.item.clone();
    edit_form(state, item, Some(target));
}

pub fn open_edit(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    let Some(product) = state.merchant.products.iter().find(|p| p.id == id && p.business_idx == owner).cloned() else {
        return;
    };
    edit_form(state, product, None);
}

fn edit_form(state: &mut State, product: MerchantProduct, online: Option<crate::cloud::store::Target>) {
    if owned_business_index(state) != Some(product.business_idx) {
        return;
    }
    state.disclosure.product_details = false;
    cancel_delete(state);
    state.merchant.draft = Some(ProductDraft {
        online,
        editing: Some(product.id),
        business_idx: product.business_idx,
        name: TextEdit::new(product.name),
        description: TextEdit::new(product.description),
        category: TextEdit::new(product.category),
        price: TextEdit::new(product.price.to_string()),
        sku: TextEdit::new(product.sku),
        track_stock: product.track_stock,
        stock: TextEdit::new(product.stock.to_string()),
        featured: product.featured,
        image_url: TextEdit::new(product.image_url),
        available: product.available,
        error: None,
    });
}

pub fn close_form(state: &mut State) {
    if !state.cloud.store.saving {
        state.merchant.draft = None;
    }
}

pub fn delete(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    if state.merchant.products.iter().any(|p| p.id == id && p.business_idx == owner) {
        state.merchant.pending_delete = Some(id);
    }
}

pub fn confirm_delete(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    if state.merchant.pending_delete != Some(id) {
        return;
    }
    state.merchant.pending_delete = None;
    state.merchant.products.retain(|p| p.id != id || p.business_idx != owner);
    sync_catalog(state);
}

pub fn cancel_delete(state: &mut State) {
    state.merchant.pending_delete = None;
}

pub fn toggle_available(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    if let Some(product) = state.merchant.products.iter_mut().find(|p| p.id == id && p.business_idx == owner) {
        product.available = !product.available;
    }
    sync_catalog(state);
}

/// Accept plain integers and Costa Rican thousands separators without
/// silently turning a negative quantity or decimal into a different amount.
fn whole_number(input: &str) -> Option<i64> {
    let mut groups = input.trim().split('.');
    let first = groups.next()?;
    if first.is_empty() || !first.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut value: i64 = first.parse().ok()?;
    for group in groups {
        if first.len() > 3 || group.len() != 3 || !group.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        value = value.checked_mul(1000)?.checked_add(group.parse().ok()?)?;
    }
    Some(value)
}

pub fn save(state: &mut State) {
    let Some(owner) = owned_business_index(state) else { return; };
    if !state.merchant.draft.as_ref().is_some_and(|draft| draft.business_idx == owner) { return; }
    let product_count = state.merchant.products.len();
    let Some(draft) = state.merchant.draft.as_mut() else {
        return;
    };
    let name = draft.name.text.trim().to_string();
    if name.is_empty() {
        draft.error = Some("Ingresa el nombre del producto.".to_string());
        return;
    }
    let online = draft.online.is_some();
    let name_limit = if online { 150 } else { 80 };
    if name.chars().count() > name_limit {
        draft.error = Some(format!("El nombre admite hasta {name_limit} caracteres."));
        return;
    }
    let input = draft.price.text.trim();
    let Some(price) = whole_number(input.strip_prefix('₡').unwrap_or(input)) else {
        draft.error = Some("Escribe el precio en colones enteros, por ejemplo 4500 o 4.500.".to_string());
        return;
    };
    if price <= 0 || price > 99_999_999 {
        draft.error = Some("El precio debe estar entre ₡1 y ₡99.999.999.".to_string());
        return;
    }
    let category = draft.category.text.trim().to_string();
    let category = if category.is_empty() {
        "Varios".to_string()
    } else {
        category
    };
    if !online && category.chars().count() > 60 {
        draft.error = Some("La categoría admite hasta 60 caracteres.".to_string());
        return;
    }
    let editing = draft.editing;
    let business_idx = draft.business_idx;
    let description = draft.description.text.trim().to_string();
    let description_limit = if online { 600 } else { 400 };
    if description.chars().count() > description_limit {
        state.disclosure.product_details = true;
        draft.error = Some(format!("La descripción admite hasta {description_limit} caracteres."));
        return;
    }
    if !online && editing.is_none() && product_count >= 256 {
        draft.error = Some("El catálogo local alcanzó el máximo de 256 productos.".to_string());
        return;
    }
    let sku = draft.sku.text.trim().to_string();
    let code_limit = if online { 60 } else { 40 };
    if sku.chars().count() > code_limit {
        state.disclosure.product_details = true;
        draft.error = Some(format!("El código interno admite hasta {code_limit} caracteres."));
        return;
    }
    let track_stock = draft.track_stock;
    let stock = match whole_number(&draft.stock.text) {
        Some(v @ 0..=1_000_000) => v as u32,
        _ if !track_stock => 0,
        _ => {
            draft.error = Some("Escribe una cantidad entera entre 0 y 1.000.000.".into());
            return;
        }
    };
    let featured = draft.featured;
    let image_url = draft.image_url.text.trim().to_string();
    if (!online && image_url.chars().count() > 500) || (!image_url.is_empty()
        && !reqwest::Url::parse(&image_url).is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.has_host())) {
        state.disclosure.product_details = true;
        draft.error = Some("Usa un enlace completo para la foto o deja el campo vacío.".to_string());
        return;
    }
    let available = draft.available;

    let mut product = MerchantProduct {
        id: editing.unwrap_or_default(), business_idx, name, description, category, price,
        available, sku, track_stock, stock, featured, image_url,
    };
    if online {
        if let Err(reason) = crate::cloud::store::save(state, product)
            && let Some(form) = &mut state.merchant.draft {
            form.error = Some(reason.into());
        }
        return;
    }
    if let Some(id) = editing {
        let Some(old) = state.merchant.products.iter_mut().find(|p| p.id == id && p.business_idx == owner) else {
            draft.error = Some("El producto ya no está en este catálogo.".into());
            return;
        };
        *old = product;
    } else {
        let id = state.merchant.next_id.max(1);
        state.merchant.next_id = id + 1;
        product.id = id;
        state.merchant.products.insert(0, product);
        reset_product_filters(state);
    }
    state.merchant.draft = None;
    sync_catalog(state);
}

/// Modal product form for the selected merchant business.
pub fn product_form(s: &State, t: &Tokens, window_h: f32) -> El {
    let Some(draft) = &s.merchant.draft else { return col() };
    let editing = draft.editing.is_some();
    let online = draft.online.is_some();
    let title = if editing { "Editar producto" } else { "Nuevo producto" };
    let mut body = merchant_ui::modal_shell(
        "merchant-product-form", if online { "Tienda en línea" } else { "En este equipo" },
        title, &PRODUCTS_ICON, 568.0, "merchant-product-close", close_form, t,
    ).gap(12.0);
    if online && s.cloud.store.saving {
        return modal_scrim("merchant-product-scrim", body.child(
            merchant_ui::info_note("Guardando el producto en tu tienda…", t).key("merchant-product-saving"),
        ), t);
    }
    let mut fields = col().w_full().gap(12.0).child(
        row().w_full().gap(12.0)
            .child(col().grow(1.0).min_w(0.0).child(merchant_ui::field(
                "merchant-product-name", "Nombre del producto", "Ej. Café con leche",
                &draft.name, |s| s.merchant.draft.as_mut().map(|d| &mut d.name), false, t,
            )))
            .child(col().w(158.0).child(merchant_ui::field(
                "merchant-product-price", "Precio en colones", "Ej. 1.500",
                &draft.price, |s| s.merchant.draft.as_mut().map(|d| &mut d.price), false, t,
            ))),
    );
    if !online {
        fields = fields.child(merchant_ui::field(
            "merchant-product-category", "Categoría", "Ej. Bebidas",
            &draft.category, |s| s.merchant.draft.as_mut().map(|d| &mut d.category), false, t,
        ));
    }
    let sold_out = draft.track_stock && whole_number(&draft.stock.text) == Some(0);
    let visibility = if !draft.available {
        "Quedará oculto hasta que lo actives."
    } else if sold_out {
        "Está agotado. Agrega unidades para ofrecerlo."
    } else if online {
        "Se mostrará en tu tienda cuando guardes."
    } else {
        "Solo aparecerá en el catálogo de este equipo."
    };
    fields = fields.child(merchant_ui::toggle_row(
        "merchant-product-available", "Mostrar a los clientes", visibility, draft.available, false, t,
        |state| {
            if let Some(d) = state.merchant.draft.as_mut() { d.available = !d.available; }
        },
    )).child(merchant_ui::toggle_row(
        "merchant-product-track-stock", "Controlar existencias",
        "Al llegar a cero se marcará como agotado.", draft.track_stock, false, t, toggle_draft_track_stock,
    ));
    if draft.track_stock {
        fields = fields.child(merchant_ui::field(
            "merchant-product-stock", "Unidades disponibles", "Ej. 12",
            &draft.stock, |s| s.merchant.draft.as_mut().map(|d| &mut d.stock), false, t,
        ));
    }
    fields = fields.child(crate::ui::disclosure(
        "merchant-product-details", if online && editing { "Descripción y foto" } else { "Descripción, foto y otros detalles" },
        s.disclosure.product_details, t, |s| s.disclosure.product_details = !s.disclosure.product_details,
    ));
    if s.disclosure.product_details {
        fields = fields.child(merchant_ui::field(
            "merchant-product-description", "Descripción", "Ingredientes, medidas o detalles del producto",
            &draft.description, |s| s.merchant.draft.as_mut().map(|d| &mut d.description), true, t,
        )).child(merchant_ui::field(
            "merchant-product-image", "Enlace de la foto", "https://…",
            &draft.image_url, |s| s.merchant.draft.as_mut().map(|d| &mut d.image_url), false, t,
        ));
        if !online || !editing {
            fields = fields.child(merchant_ui::field(
                "merchant-product-sku", "Código interno (SKU)", "Ej. CAF-01",
                &draft.sku, |s| s.merchant.draft.as_mut().map(|d| &mut d.sku), false, t,
            )).child(merchant_ui::toggle_row(
                "merchant-product-featured", "Destacar producto", "Marcar como destacado en tu catálogo.",
                draft.featured, false, t, toggle_draft_featured,
            ));
        }
    }
    let inset = if draft.error.is_some() { 264.0 } else { 206.0 };
    body = body.child(
        col().key("merchant-product-fields").w_full()
            .max_h((window_h - inset).clamp(120.0, 506.0)).min_h(0.0)
            .scroll(ScrollSpec::default()).scroll_edge_fade(12.0)
            .pr(6.0).pb(32.0).child(fields),
    );
    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error("merchant-product-error", error, t));
    }
    let save_label = match (online, editing, draft.available) {
        (true, false, true) => "Publicar producto",
        (true, _, false) => "Guardar oculto",
        (true, true, true) => "Guardar en la tienda",
        (false, true, _) => "Guardar cambios",
        (false, false, _) => "Crear producto",
    };
    let button = crate::ui::button_tx(
        "merchant-product-save", save_label, None, crate::ui::ButtonTone::Primary,
        crate::ui::ButtonSize::Regular, None, t, move |state, tx| {
            save(state);
            if state.merchant.draft.is_none() && !online {
                if !editing {
                    tx.scroll_to_instant("merchant-catalog-scroll", 0.0, 0.0);
                }
                crate::toasts::push(state, tx, "Producto guardado en este equipo", crate::toasts::ToastKind::Success);
            }
        },
    );
    body = body.child(merchant_ui::divider(t)).child(
        row().w_full().center_y().justify_end().gap(8.0)
            .child(merchant_ui::button("merchant-product-cancel", "Cancelar", None, false, t, close_form))
            .child(if online { button } else { button.default_button() }),
    );
    modal_scrim("merchant-product-scrim", body, t)
}

pub fn product_thumbnail(s: &State, product: &MerchantProduct, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.remote(&product.image_url));
    let tile = el().size(48.0, 48.0).radius(10.0).clip_rounded(10.0)
        .fill(t.control).center().shrink();
    if let Some(photo) = photo {
        tile.pixels_fit(photo.pixels(), SurfaceFit::Fill)
    } else {
        tile.child(icon(&PRODUCTS_ICON, 20.0).color(t.text_secondary))
    }
}

pub fn product_row(s: &State, product: &MerchantProduct, online: bool, t: &Tokens) -> El {
    use crate::ui::{ButtonSize, ButtonTone, button, button_tx};
    let id = product.id;
    let deleting = !online && s.merchant.pending_delete == Some(id);
    let frame = row()
        .key(format!("merchant-local-product-{id}"))
        .w_full()
        .min_h(78.0)
        .padding(12.0)
        .gap(12.0)
        .center_y()
        .radius(crate::ui::CARD_RADIUS)
        .continuous_corners()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout();
    if deleting {
        return frame.child(
            row().key("merchant-delete-banner").w_full().center_y().gap(8.0)
                .on_escape(|state: &mut State, _| cancel_delete(state))
                .child(
                    col().grow(1.0).min_w(0.0).gap(3.0)
                        .child(text(format!("¿Eliminar «{}»?", product.name))
                            .font(theme::CARD_TITLE).color(t.text).wrap())
                        .child(text("Se quitará de este equipo. Esta acción no se puede deshacer.")
                            .font(theme::CAPTION).color(t.text_secondary).wrap()),
                )
                .child(button(format!("merchant-delete-confirm-{id}"), "Eliminar", None,
                    ButtonTone::Danger, ButtonSize::Regular, None, t, move |state| confirm_delete(state, id)))
                .child(merchant_ui::button(format!("merchant-delete-cancel-{id}"), "Cancelar", None, false, t, cancel_delete))
        );
    }
    let available = product.available;
    let (status, tone) = match product.visibility() {
        ProductFilter::Hidden => ("Oculto", Tone::Neutral),
        ProductFilter::SoldOut => ("Agotado", Tone::Warning),
        _ => ("Disponible", Tone::Success),
    };
    let mut meta = vec![format_price(product.price)];
    if product.track_stock {
        meta.push(match product.stock {
            1 => "1 unidad".to_string(),
            n => format!("{n} unidades"),
        });
    }
    if !product.category.is_empty() { meta.push(product.category.clone()); }
    if !product.sku.is_empty() { meta.push(product.sku.clone()); }
    if product.featured { meta.push("Destacado".into()); }
    let meta = meta.join(" · ");
    let mut actions = row().center_y().gap(8.0).child(
        button(format!("merchant-edit-{id}"),
            if product.visibility() == ProductFilter::SoldOut { "Reponer" } else { "Editar" },
            None, ButtonTone::Secondary, ButtonSize::Compact, None, t,
            move |state| edit_product(state, id, online))
            .label(format!("Editar {}", product.name)),
    );
    if !online {
        let toggle = if available { "Ocultar" } else { "Mostrar" };
        actions = actions
            .child(button(format!("merchant-toggle-{id}"), toggle, None, ButtonTone::Quiet,
                ButtonSize::Compact, None, t, move |state| toggle_available(state, id))
                .label(format!("{toggle} {}", product.name)))
            .child(button_tx(format!("merchant-delete-{id}"), "Eliminar", None, ButtonTone::Quiet,
                ButtonSize::Compact, None, t, move |state, tx| {
                    delete(state, id);
                    tx.focus(format!("merchant-delete-cancel-{id}"), true);
                }).label(format!("Eliminar {}", product.name)));
    }
    frame.child(product_thumbnail(s, product, t))
        .child(
            col().grow(1.0).min_w(0.0).gap(4.0)
                .child(text(product.name.clone()).font(theme::CARD_TITLE).color(t.text)
                    .truncate().help_when_truncated(product.name.clone()))
                .child(text(meta.clone()).font(theme::CAPTION).color(t.text_secondary)
                    .truncate().help_when_truncated(meta)),
        )
        .child(merchant_ui::badge(status, tone, t))
        .child(actions)
}

pub fn add_button(key: &'static str, t: &Tokens, business_idx: usize) -> El {
    merchant_ui::button(
        key,
        "Nuevo producto",
        Some(&PLUS_ICON),
        true,
        t,
        move |state: &mut State| open_new(state, business_idx),
    )
}

// ---------------------------------------------------------------------------
// Business operations model: promotions, hours, team and local order stages
// ---------------------------------------------------------------------------

pub fn ensure_hours(state: &mut State, business_idx: usize) {
    if owned_business_index(state) != Some(business_idx) { return; }
    if state
        .merchant
        .hours
        .iter()
        .any(|h| h.business_idx == business_idx)
    {
        return;
    }
    for day in 0..7u8 {
        state.merchant.hours.push(DayHours {
            business_idx,
            day,
            open: false,
            from: "09:00".to_string(),
            to: "18:00".to_string(),
        });
    }
}

pub fn hours_for(state: &State, business_idx: usize) -> Vec<DayHours> {
    let mut out = Vec::with_capacity(7);
    for day in 0..7u8 {
        let found = state
            .merchant
            .hours
            .iter()
            .find(|h| h.business_idx == business_idx && h.day == day)
            .cloned();
        out.push(found.unwrap_or(DayHours {
            business_idx,
            day,
            open: false,
            from: "09:00".to_string(),
            to: "18:00".to_string(),
        }));
    }
    out
}

pub fn toggle_day(state: &mut State, business_idx: usize, day: u8) {
    if owned_business_index(state) != Some(business_idx) { return; }
    ensure_hours(state, business_idx);
    if let Some(row) = state
        .merchant
        .hours
        .iter_mut()
        .find(|h| h.business_idx == business_idx && h.day == day)
    {
        row.open = !row.open;
    }
}

pub fn open_hours_edit(state: &mut State, business_idx: usize, day: u8) {
    if owned_business_index(state) != Some(business_idx) { return; }
    ensure_hours(state, business_idx);
    let Some(row) = state
        .merchant
        .hours
        .iter()
        .find(|h| h.business_idx == business_idx && h.day == day)
        .cloned()
    else {
        return;
    };
    state.merchant.hours_draft = Some(HoursDraft {
        business_idx,
        day,
        from: TextEdit::new(row.from),
        to: TextEdit::new(row.to),
        error: None,
    });
}

pub fn close_hours_edit(state: &mut State) {
    state.merchant.hours_draft = None;
}

fn valid_time(value: &str) -> bool {
    let Some((h, m)) = value.trim().split_once(':') else {
        return false;
    };
    if h.len() != 2 || m.len() != 2 {
        return false;
    }
    let (Ok(h), Ok(m)) = (h.parse::<u32>(), m.parse::<u32>()) else {
        return false;
    };
    h < 24 && m < 60
}

pub fn save_hours_edit(state: &mut State) {
    let Some(owner) = owned_business_index(state) else { return; };
    if !state.merchant.hours_draft.as_ref().is_some_and(|draft| draft.business_idx == owner) { return; }
    let Some(draft) = state.merchant.hours_draft.as_mut() else {
        return;
    };
    let from = draft.from.text.trim().to_string();
    let to = draft.to.text.trim().to_string();
    if !valid_time(&from) || !valid_time(&to) {
        draft.error = Some("Usa formato HH:MM, por ejemplo 09:00.".to_string());
        return;
    }
    if from >= to {
        draft.error = Some("La hora de cierre debe ser después de la apertura.".to_string());
        return;
    }
    let business_idx = draft.business_idx;
    let day = draft.day;
    if let Some(row) = state
        .merchant
        .hours
        .iter_mut()
        .find(|h| h.business_idx == business_idx && h.day == day)
    {
        row.from = from;
        row.to = to;
        row.open = true;
    }
    state.merchant.hours_draft = None;
}

pub fn open_new_promo(state: &mut State, business_idx: usize) {
    if owned_business_index(state) != Some(business_idx) { return; }
    state.merchant.promo_draft = Some(PromoDraft {
        editing: None,
        business_idx,
        code: TextEdit::default(),
        kind: PromoKind::Percent,
        value: TextEdit::new("10"),
        min_order: TextEdit::default(),
        active: true,
        error: None,
    });
}

pub fn open_edit_promo(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    let Some(promo) = state.merchant.promotions.iter().find(|p| p.id == id && p.business_idx == owner).cloned() else {
        return;
    };
    state.merchant.promo_draft = Some(PromoDraft {
        editing: Some(id),
        business_idx: promo.business_idx,
        code: TextEdit::new(promo.code),
        kind: promo.kind,
        value: TextEdit::new(promo.value.to_string()),
        min_order: TextEdit::new(promo.min_order.to_string()),
        active: promo.active,
        error: None,
    });
}

pub fn close_promo_form(state: &mut State) {
    state.merchant.promo_draft = None;
}

pub fn save_promo(state: &mut State) {
    let Some(owner) = owned_business_index(state) else { return; };
    if !state.merchant.promo_draft.as_ref().is_some_and(|draft| draft.business_idx == owner) { return; }
    let Some(draft) = state.merchant.promo_draft.as_mut() else {
        return;
    };
    let code = draft.code.text.trim().to_ascii_uppercase();
    let valid_code = code.len() >= 3
        && code.len() <= 20
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid_code {
        draft.error = Some("El código debe tener 3-20 caracteres (A-Z, 0-9, -).".to_string());
        return;
    }
    let digits: String = draft
        .value
        .text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let Ok(value) = digits.parse::<i64>() else {
        draft.error = Some("Ingresa un valor válido.".to_string());
        return;
    };
    if draft.kind != PromoKind::FreeDelivery && value <= 0 {
        draft.error = Some("El descuento debe ser mayor que cero.".to_string());
        return;
    }
    if draft.kind == PromoKind::Percent && value > 90 {
        draft.error = Some("El porcentaje no puede superar 90%.".to_string());
        return;
    }
    let min_digits: String = draft
        .min_order
        .text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let min_order = if min_digits.is_empty() {
        0
    } else {
        match min_digits.parse::<i64>() {
            Ok(v) if v >= 0 => v,
            _ => {
                draft.error = Some("El mínimo de pedido no es válido.".to_string());
                return;
            }
        }
    };
    let editing = draft.editing;
    let business_idx = draft.business_idx;
    let active = draft.active;
    let kind = draft.kind;
    if editing.is_none()
        && state
            .merchant
            .promotions
            .iter()
            .any(|p| p.business_idx == business_idx && p.code == code)
    {
        draft.error = Some("Ya existe una promoción con ese código.".to_string());
        return;
    }
    if let Some(id) = editing {
        if let Some(promo) = state.merchant.promotions.iter_mut().find(|p| p.id == id && p.business_idx == owner) {
            promo.code = code;
            promo.kind = kind;
            promo.value = value;
            promo.min_order = min_order;
            promo.active = active;
        }
    } else {
        let id = state.merchant.next_promo_id.max(1);
        state.merchant.next_promo_id = id + 1;
        state.merchant.promotions.push(MerchantPromotion {
            id,
            business_idx,
            code,
            kind,
            value,
            min_order,
            active,
        });
    }
    state.merchant.promo_draft = None;
}

pub fn toggle_promo(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    if let Some(promo) = state.merchant.promotions.iter_mut().find(|p| p.id == id && p.business_idx == owner) {
        promo.active = !promo.active;
    }
}

pub fn delete_promo(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    state.merchant.promotions.retain(|p| p.id != id || p.business_idx != owner);
}

pub fn open_team_form(state: &mut State) {
    let Some(business_idx) = owned_business_index(state) else { return; };
    state.merchant.team_draft = Some(TeamDraft { business_idx, ..Default::default() });
}

pub fn close_team_form(state: &mut State) {
    state.merchant.team_draft = None;
}

pub fn save_team_member(state: &mut State, business_idx: usize) {
    let Some(owner) = owned_business_index(state) else { return; };
    if !state.merchant.team_draft.as_ref().is_some_and(|draft| draft.business_idx == owner) { return; }
    if owned_business_index(state) != Some(business_idx) { return; }
    let Some(draft) = state.merchant.team_draft.as_mut() else {
        return;
    };
    let name = draft.name.text.trim().to_string();
    if name.chars().count() < 2 {
        draft.error = Some("Ingresa el nombre del integrante.".to_string());
        return;
    }
    if name.chars().count() > 60 {
        draft.error = Some("El nombre admite hasta 60 caracteres.".to_string());
        return;
    }
    let role = draft.role;
    let id = state.merchant.next_team_id.max(1);
    state.merchant.next_team_id = id + 1;
    state.merchant.team.push(TeamMember {
        id,
        business_idx,
        name,
        role,
        active: true,
    });
    state.merchant.team_draft = None;
}

pub fn toggle_team_member(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    if let Some(member) = state.merchant.team.iter_mut().find(|m| m.id == id && m.business_idx == owner) {
        member.active = !member.active;
    }
}

pub fn delete_team_member(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    state.merchant.team.retain(|m| m.id != id || m.business_idx != owner);
}

pub fn categories_for(state: &State, business_idx: usize) -> Vec<MerchantCategory> {
    state
        .merchant
        .categories
        .iter()
        .filter(|c| c.business_idx == business_idx)
        .cloned()
        .collect()
}

pub fn open_new_category(state: &mut State, business_idx: usize) {
    if owned_business_index(state) != Some(business_idx) { return; }
    state.merchant.category_draft = Some(CategoryDraft {
        editing: None,
        business_idx,
        name: TextEdit::default(),
        error: None,
    });
}

pub fn open_edit_category(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    let Some(cat) = state.merchant.categories.iter().find(|c| c.id == id && c.business_idx == owner).cloned() else {
        return;
    };
    state.merchant.category_draft = Some(CategoryDraft {
        editing: Some(id),
        business_idx: cat.business_idx,
        name: TextEdit::new(cat.name),
        error: None,
    });
}

pub fn close_category_form(state: &mut State) {
    state.merchant.category_draft = None;
}

pub fn save_category(state: &mut State) {
    let Some(owner) = owned_business_index(state) else { return; };
    if !state.merchant.category_draft.as_ref().is_some_and(|draft| draft.business_idx == owner) { return; }
    let Some(draft) = state.merchant.category_draft.as_mut() else {
        return;
    };
    let name = draft.name.text.trim().to_string();
    if name.is_empty() {
        draft.error = Some("Ingresa el nombre de la categoría.".to_string());
        return;
    }
    if name.chars().count() > 60 {
        draft.error = Some("La categoría admite hasta 60 caracteres.".to_string());
        return;
    }
    let business_idx = draft.business_idx;
    let editing = draft.editing;
    if state.merchant.categories.iter().any(|c| {
        c.business_idx == business_idx && c.name.eq_ignore_ascii_case(&name) && Some(c.id) != editing
    }) {
        draft.error = Some("Ya existe una categoría con ese nombre.".to_string());
        return;
    }
    if let Some(id) = editing {
        let old_name = state
            .merchant
            .categories
            .iter()
            .find(|c| c.id == id && c.business_idx == owner)
            .map(|c| c.name.clone());
        if let Some(cat) = state.merchant.categories.iter_mut().find(|c| c.id == id && c.business_idx == owner) {
            cat.name = name.clone();
        }
        if let Some(old_name) = old_name {
            for product in &mut state.merchant.products {
                if product.business_idx == business_idx && product.category == old_name {
                    product.category = name.clone();
                }
            }
            sync_catalog(state);
        }
    } else {
        let id = state.merchant.next_category_id.max(1);
        state.merchant.next_category_id = id + 1;
        state.merchant.categories.push(MerchantCategory {
            id,
            business_idx,
            name,
        });
    }
    state.merchant.category_draft = None;
}

pub fn delete_category(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    let Some(cat) = state.merchant.categories.iter().find(|c| c.id == id && c.business_idx == owner).cloned() else {
        return;
    };
    state.merchant.categories.retain(|c| c.id != id || c.business_idx != owner);
    for product in &mut state.merchant.products {
        if product.business_idx == cat.business_idx && product.category == cat.name {
            product.category = "Varios".to_string();
        }
    }
    sync_catalog(state);
}

pub fn order_stage(state: &State, number: &str) -> u8 {
    state
        .merchant
        .order_stages
        .iter()
        .find(|(n, _)| n == number)
        .map(|(_, stage)| *stage)
        .unwrap_or(0)
}

pub fn set_order_stage(state: &mut State, number: &str, stage: u8) {
    let stage = stage.min(3);
    if let Some(entry) = state
        .merchant
        .order_stages
        .iter_mut()
        .find(|(n, _)| n == number)
    {
        entry.1 = stage;
    } else {
        state.merchant.order_stages.push((number.to_string(), stage));
    }
}

pub fn advance_order_stage(state: &mut State, number: &str) {
    let next = (order_stage(state, number) + 1).min(3);
    set_order_stage(state, number, next);
}

/// Signed-in Negocio onboarding: create the account's own business before
/// managing its catalog. Keeps merchant ownership tied to the account.
pub fn business_setup_panel(s: &State, t: &Tokens) -> El {
    if !s.account.as_ref().is_some_and(|a| a.role == Role::Negocio && !a.email.trim().is_empty()) {
        return panel_shell("panel-left", t).child(merchant_ui::empty_state(
            "merchant-sign-in", &STORE_ICON, "Tu negocio",
            "Inicia sesión con tu cuenta de negocio para gestionar tus productos y pedidos.",
            Some(merchant_ui::button("merchant-sign-in-button", "Iniciar sesión", None, true, t,
                |state| {
                    state.auth.open = true;
                    state.auth.screen = crate::auth::Screen::SignIn;
                })), t,
        ));
    }
    if s.cloud.merchant_loading || s.cloud.merchant_failed {
        let failed = s.cloud.merchant_failed;
        return panel_shell("panel-left", t).child(merchant_ui::empty_state(
            "merchant-account-status", &STORE_ICON,
            if failed { "No pudimos abrir tu negocio" } else { "Buscando tu negocio…" },
            if failed { "Revisa tu conexión y vuelve a intentar." } else { "Estamos revisando los datos de tu cuenta." },
            failed.then(|| merchant_ui::button(
                "merchant-retry-account", "Volver a intentar", None, true, t, crate::cloud::request_merchant,
            )), t,
        ));
    }
    let draft = &s.merchant.business_draft;
    let identity = merchant_ui::surface("business-identity-card", t)
        .padding(16.0)
        .child(merchant_ui::field(
            "business-name", "Nombre del negocio", "Ej. Soda La Marina", &draft.name,
            |s| Some(&mut s.merchant.business_draft.name), false, t,
        ))
        .child(merchant_ui::field(
            "business-category", "Categoría", "Ej. Panadería", &draft.category,
            |s| Some(&mut s.merchant.business_draft.category), false, t,
        ))
        .child(merchant_ui::field(
            "business-address", "Dirección", "Calle, barrio o lugar de referencia", &draft.address,
            |s| Some(&mut s.merchant.business_draft.address), false, t,
        ))
        .child(address_search(s, "business-geocode", t));
    let mut form = col().key("business-setup").w_full().max_w(1080.0).gap(14.0)
        .child(merchant_ui::page_header(
            "business-setup-header", "", "Configura tu negocio",
            "Escribe los datos de tu negocio y elige el punto de retiro. Se guardarán en este equipo.", None, t,
        ))
        .child(
            row().w_full().flex_wrap().items_start().gap(14.0)
                .child(col().grow(1.0).min_w(266.0).child(identity))
                .child(col().grow(1.15).min_w(290.0).child(
                    merchant_ui::surface("business-location-card", t).padding(16.0)
                        .child(text("Punto de retiro").font(theme::SECTION_TITLE).color(t.text))
                        .child(text("Haz clic en el mapa para elegir o corregir la ubicación.")
                            .font(theme::CAPTION).color(t.text_secondary).wrap())
                        .child(location::map_panel(s, t, false))
                        .child(coordinate_fields(s, t)),
                )),
        );
    if let Some(error) = &draft.error {
        form = form.child(merchant_ui::modal_error("business-setup-error", error, t));
    }
    let submit = crate::ui::button(
        "business-create", "Crear mi negocio", None, crate::ui::ButtonTone::Primary,
        crate::ui::ButtonSize::Regular,
        s.merchant.finding_address.is_some().then_some("Espera a que termine la búsqueda."),
        t, create_business,
    ).default_button();
    form = form.child(
        row().w_full().center_y().justify_between().gap(12.0)
            .child(text("Podrás editar estos datos en Ubicaciones.")
                .font(theme::CAPTION).color(t.text_secondary).wrap().grow(1.0).min_w(0.0))
            .child(submit),
    );
    panel_shell("panel-left", t).child(page_scroll("business-setup-scroll").child(form))
}

fn address_search(s: &State, key: &'static str, t: &Tokens) -> El {
    let busy = s.merchant.finding_address.is_some();
    crate::ui::button(
        key, if busy { "Buscando…" } else { "Buscar en el mapa" }, Some(&MAP_PIN_ICON),
        crate::ui::ButtonTone::Secondary, crate::ui::ButtonSize::Regular,
        busy.then_some("Ya estamos buscando esta dirección."), t, crate::cloud::geocode_business,
    )
}

fn coordinate_fields(s: &State, t: &Tokens) -> El {
    let draft = &s.merchant.business_draft;
    let mut body = col().w_full().gap(10.0).child(crate::ui::disclosure(
        "business-coordinates", "Ingresar coordenadas", s.disclosure.business_coordinates, t,
        |s| s.disclosure.business_coordinates = !s.disclosure.business_coordinates,
    ));
    if s.disclosure.business_coordinates {
        body = body.child(
            row().w_full().gap(10.0)
                .child(col().grow(1.0).min_w(0.0).child(merchant_ui::field(
                    "business-lat", "Latitud", "Ej. 9,98", &draft.lat,
                    |s| Some(&mut s.merchant.business_draft.lat), false, t,
                )))
                .child(col().grow(1.0).min_w(0.0).child(merchant_ui::field(
                    "business-lng", "Longitud", "Ej. -83,03", &draft.lng,
                    |s| Some(&mut s.merchant.business_draft.lng), false, t,
                ))),
        );
    }
    body
}

fn op_button(
    key: String,
    label: &'static str,
    glyph: &'static rune::Icon,
    primary: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    merchant_ui::button(key, label, Some(glyph), primary, t, on_press)
}

fn page_scroll(key: &'static str) -> El {
    merchant_ui::page_scroll(key)
}

// ---------------------------------------------------------------------------
// Promociones
// ---------------------------------------------------------------------------

pub fn promotions_panel(s: &State, t: &Tokens) -> El {
    let Some(business_idx) = owned_business_index(s) else { return business_setup_panel(s, t); };
    let business_name = catalog::businesses()
        .get(business_idx)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    let promos: Vec<&MerchantPromotion> = s
        .merchant
        .promotions
        .iter()
        .filter(|p| p.business_idx == business_idx)
        .collect();
    let active_count = promos.iter().filter(|p| p.active).count();
    let subtitle = format!(
        "{business_name} · {} {} · {} activas",
        promos.len(),
        if promos.len() == 1 { "promoción" } else { "promociones" },
        active_count
    );
    let mut body = page_scroll("merchant-promos-scroll").child(merchant_ui::page_header(
        "merchant-promos-header",
        "PROMOCIONES",
        "Promociones",
        subtitle,
        Some(merchant_ui::button(
            "merchant-promo-add",
            "Nueva promoción",
            Some(&PLUS_ICON),
            true,
            t,
            move |state| open_new_promo(state, business_idx),
        )),
        t,
    ));

    if promos.is_empty() {
        body = body.child(merchant_ui::empty_state(
            "merchant-promos-empty",
            &TAG_ICON,
            "Sin promociones todavía",
            "Crea un código de descuento o envío gratis para tu negocio. Se guarda en este dispositivo.",
            Some(merchant_ui::button(
                "merchant-promo-empty-add",
                "Crear promoción",
                Some(&PLUS_ICON),
                true,
                t,
                move |state| open_new_promo(state, business_idx),
            )),
            t,
        ));
    } else {
        let mut grid = el()
            .key("merchant-promos-grid")
            .w_full()
            .auto_fit_columns(300.0)
            .gap(12.0);
        for promo in promos {
            let id = promo.id;
            let kind_detail = match promo.kind {
                PromoKind::Percent => format!("{}% de descuento", promo.value),
                PromoKind::Fixed => format!("{} de descuento", format_price(promo.value)),
                PromoKind::FreeDelivery => "Envío gratis".to_string(),
            };
            let min_detail = if promo.min_order > 0 {
                format!("Mínimo {}", format_price(promo.min_order))
            } else {
                "Sin mínimo".to_string()
            };
            grid = grid.child(
                col()
                    .key(format!("merchant-promo-{id}"))
                    .w_full()
                    .min_w(0.0)
                    .padding(16.0)
                    .gap(12.0)
                    .radius(16.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(12.0)
                            .child(merchant_ui::icon_tile(&TAG_ICON, 36.0, t))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(promo.code.clone())
                                            .font(theme::PANEL_TITLE)
                                            .color(t.text)
                                            .truncate(),
                                    )
                                    .child(
                                        text(promo.kind.label())
                                            .font(theme::CHIP_SUB)
                                            .color(t.text_secondary),
                                    ),
                            )
                            .child(merchant_ui::badge(
                                if promo.active { "Activa" } else { "Pausada" },
                                if promo.active { Tone::Success } else { Tone::Neutral },
                                t,
                            )),
                    )
                    .child(
                        text(kind_detail)
                            .font(theme::SECTION_TITLE)
                            .color(t.text)
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(merchant_ui::meta_chip(&BANKNOTE_ICON, min_detail, t))
                            .child(
                                text(if promo.active {
                                    "Visible en el perfil"
                                } else {
                                    "Fuera de circulación"
                                })
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                            ),
                    )
                    .child(merchant_ui::divider(t))
                    .child(
                        row()
                            .w_full()
                            .flex_wrap()
                            .gap(8.0)
                            .child(op_button(
                                format!("merchant-promo-toggle-{id}"),
                                if promo.active { "Pausar" } else { "Activar" },
                                &REPEAT_ICON,
                                false,
                                t,
                                move |state| toggle_promo(state, id),
                            ))
                            .child(op_button(
                                format!("merchant-promo-edit-{id}"),
                                "Editar",
                                &EDIT_ICON,
                                false,
                                t,
                                move |state| open_edit_promo(state, id),
                            ))
                            .child(op_button(
                                format!("merchant-promo-delete-{id}"),
                                "Eliminar",
                                &TRASH_ICON,
                                false,
                                t,
                                move |state| delete_promo(state, id),
                            )),
                    ),
            );
        }
        body = body.child(grid);
    }

    body = body.child(merchant_ui::info_note(
        "Las promociones locales quedan guardadas en tu perfil; su publicación en Cliente llegará con la API de promociones del servidor.",
        t,
    ));
    panel_shell("panel-left", t).child(body)
}

// ---------------------------------------------------------------------------
// Horario
// ---------------------------------------------------------------------------

pub fn hours_panel(s: &State, t: &Tokens) -> El {
    let Some(business_idx) = owned_business_index(s) else { return business_setup_panel(s, t); };
    let business_name = catalog::businesses()
        .get(business_idx)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    let rows = hours_for(s, business_idx);
    let open_days = rows.iter().filter(|r| r.open).count();
    let mut body = page_scroll("merchant-hours-scroll").child(merchant_ui::page_header(
        "merchant-hours-header",
        "HORARIO",
        "Horario de atención",
        format!("{business_name} · {open_days} de 7 días abiertos"),
        Some(merchant_ui::badge(
            format!("{open_days} días abiertos"),
            if open_days > 0 { Tone::Success } else { Tone::Neutral },
            t,
        )),
        t,
    ));
    let mut schedule = merchant_ui::surface("merchant-hours-list", t).gap(0.0);
    for (idx, row_data) in rows.into_iter().enumerate() {
        if idx > 0 {
            schedule = schedule.child(merchant_ui::divider(t));
        }
        let day = row_data.day;
        let label = WEEKDAYS[day as usize];
        let open = row_data.open;
        schedule = schedule.child(
            row()
                .key(format!("merchant-hours-day-{day}"))
                .w_full()
                .center_y()
                .gap(12.0)
                .padding(14.0)
                .child(
                    row()
                        .key(format!("hours-toggle-{day}"))
                        .role("switch")
                        .label(format!("{label}, {}", if open { "abierto" } else { "cerrado" }))
                        .checked(open)
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, t.focus)
                        .h(32.0)
                        .px(10.0)
                        .gap(7.0)
                        .radius(16.0)
                        .center_y()
                        .shrink()
                        .fill(if open { t.accent_soft } else { t.panel })
                        .border(1.0, if open { t.accent_border } else { t.control_border })
                        .border_layout()
                        .hover(t.hover)
                        .press(t.press)
                        .on_press(move |state: &mut State| toggle_day(state, business_idx, day))
                        .child(
                            el().size(16.0, 16.0)
                                .radius(8.0)
                                .center()
                                .fill(if open { t.accent } else { t.control_strong })
                                .child(if open {
                                    icon(&CHECK_ICON, 10.0).color(t.on_accent)
                                } else {
                                    el()
                                }),
                        )
                        .child(text(label).font(theme::TAB_LABEL).color(t.text)),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .center_y()
                        .gap(8.0)
                        .child(
                            icon(&CLOCK_ICON, 14.0).color(if open {
                                t.text_secondary
                            } else {
                                t.text_secondary
                            }),
                        )
                        .child(
                            text(if open {
                                format!("{} – {}", row_data.from, row_data.to)
                            } else {
                                "Cerrado".to_string()
                            })
                            .font(if open { theme::PRICE } else { theme::TAB_LABEL })
                            .color(if open { t.text } else { t.text_secondary }),
                        ),
                )
                .child(op_button(
                    format!("hours-edit-{day}"),
                    "Editar",
                    &CLOCK_ICON,
                    false,
                    t,
                    move |state| open_hours_edit(state, business_idx, day),
                )),
        );
    }
    body = body
        .child(schedule)
        .child(merchant_ui::info_note(
            "El horario es local y se guarda con tu negocio; la API de horarios del servidor lo sincronizará cuando se conecte.",
            t,
        ));
    panel_shell("panel-left", t).child(body)
}

// ---------------------------------------------------------------------------
// Ubicaciones / perfil del negocio
// ---------------------------------------------------------------------------

pub fn locations_panel(s: &State, t: &Tokens) -> El {
    let Some(business_idx) = owned_business_index(s) else { return business_setup_panel(s, t); };
    let businesses = catalog::businesses();
    let business = businesses.get(business_idx);
    let business_name = business.map(|b| b.name.clone()).unwrap_or_default();
    let category = business.map(|b| b.category.clone()).unwrap_or_default();
    let address = business.map(|b| b.address.clone()).unwrap_or_default();
    let coords = business
        .map(|b| format!("{:.5}, {:.5}", b.lat, b.lng))
        .unwrap_or_default();
    let paused = business_paused(s);
    let local = owned_business_index(s).is_some();
    let edit_action = if local {
        Some(op_button(
            "business-edit-open".to_string(),
            "Editar negocio",
            &EDIT_ICON,
            true,
            t,
            open_edit_business,
        ))
    } else {
        None
    };
    let mut body = page_scroll("merchant-locations-scroll").child(merchant_ui::page_header(
        "merchant-locations-header",
        "UBICACIONES",
        "Ubicación del negocio",
        format!("{business_name} · {category} · {address}"),
        edit_action,
        t,
    ));

    let cover = match s.photos.as_ref().and_then(|photos| photos.business_large(business_idx)) {
        Some(photo) => el()
            .w_full()
            .h(116.0)
            .fill(t.control_strong)
            .child(
                el()
                    .w_full()
                    .h_full()
                    .pixels_fit(photo.pixels(), SurfaceFit::Fill),
            ),
        None => el()
            .w_full()
            .h(116.0)
            .fill(t.control_strong)
            .center()
            .child(icon(&STORE_ICON, 30.0).color(t.accent_text)),
    };

    let info_cell = |label: &'static str, value: String| {
        col()
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(label)
                    .font(theme::EYEBROW)
                    .color(t.text_secondary),
            )
            .child(text(value).font(theme::BODY).color(t.text).wrap())
    };

    let card = col()
        .key("merchant-location-card")
        .w_full()
        .radius(16.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(16.0)
        .child(
            el()
                .w_full()
                .child(cover)
                .child(
                    row()
                        .w_full()
                        .padding(16.0)
                        .center_y()
                        .gap(12.0)
                        .child(merchant_ui::icon_tile(&MAP_PIN_ICON, 40.0, t))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(business_name.to_string())
                                        .font(theme::SECTION_TITLE)
                                        .color(t.text)
                                        .truncate(),
                                )
                                .child(
                                    text(format!("{category} · {address}"))
                                        .font(theme::CAPTION)
                                        .color(t.text_secondary)
                                        .truncate(),
                                ),
                        )
                        .child(merchant_ui::badge(
                            if paused { "Pedidos pausados" } else { "Abierto" },
                            if paused { Tone::Warning } else { Tone::Success },
                            t,
                        )),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(16.0)
                .gap(14.0)
                .child(
                    el()
                        .w_full()
                        .auto_fit_columns(220.0)
                        .gap(12.0)
                        .child(info_cell("CATEGORÍA", category.to_string()))
                        .child(info_cell("DIRECCIÓN", address.to_string()))
                        .child(info_cell("COORDENADAS", coords)),
                )
                .child(merchant_ui::divider(t))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .center_y()
                        .justify_between()
                        .gap(10.0)
                        .child(
                            text(if paused {
                                "Los pedidos nuevos están en pausa."
                            } else {
                                "Tu negocio está recibiendo pedidos."
                            })
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary)
                            .wrap()
                            .grow(1.0)
                            .min_w(180.0),
                        )
                        .child(op_button(
                            "business-pause-toggle".to_string(),
                            if paused { "Reanudar pedidos" } else { "Pausar pedidos" },
                            &REPEAT_ICON,
                            paused,
                            t,
                            |state| toggle_business_paused(state),
                        )),
                ),
        );

    let map_card = merchant_ui::surface("merchant-location-map-card", t)
        .child(merchant_ui::section_bar(
            "merchant-location-map-header",
            "Mapa",
            "Arrastra para mover · Ctrl + scroll para zoom · toca para fijar"
                .to_string(),
            None,
            t,
        ))
        .child(
            el()
                .w_full()
                .radius(14.0)
                .clip_rounded(14.0)
                .child(location::map_panel(s, t, true)),
        );

    body = body
        .child(card)
        .child(map_card)
        .child(merchant_ui::info_note(
            "El mapa usa OpenStreetMap con la ubicación real del negocio. Los cambios de ubicación se guardan con tu perfil y se envían al servidor cuando el negocio está conectado.",
            t,
        ));
    panel_shell("panel-left", t).child(body)
}

// ---------------------------------------------------------------------------
// Equipo
// ---------------------------------------------------------------------------

fn initials(name: &str) -> String {
    let mut out = String::new();
    for part in name.split_whitespace() {
        if let Some(ch) = part.chars().next() {
            out.extend(ch.to_uppercase());
            if out.chars().count() == 2 {
                break;
            }
        }
    }
    if out.is_empty() {
        "?".to_string()
    } else {
        out
    }
}

pub fn team_panel(s: &State, t: &Tokens) -> El {
    let Some(business_idx) = owned_business_index(s) else { return business_setup_panel(s, t); };
    let business_name = catalog::businesses()
        .get(business_idx)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    let members: Vec<&TeamMember> = s
        .merchant
        .team
        .iter()
        .filter(|m| m.business_idx == business_idx)
        .collect();
    let member_count = match members.len() {
        1 => "1 integrante".to_string(),
        n => format!("{n} integrantes"),
    };
    let mut body = page_scroll("merchant-team-scroll").child(merchant_ui::page_header(
        "merchant-team-header",
        "EQUIPO",
        "Equipo del negocio",
        format!("{business_name} · {member_count}"),
        Some(merchant_ui::button(
            "merchant-team-add",
            "Agregar integrante",
            Some(&PLUS_ICON),
            true,
            t,
            |state| open_team_form(state),
        )),
        t,
    ));
    if members.is_empty() {
        body = body.child(merchant_ui::empty_state(
            "merchant-team-empty",
            &CUSTOMERS_ICON,
            "Sin integrantes todavía",
            "Agrega a las personas de tu equipo con su rol. El equipo es local hasta conectar la API de membresías.",
            Some(merchant_ui::button(
                "merchant-team-empty-add",
                "Agregar integrante",
                Some(&PLUS_ICON),
                true,
                t,
                |state| open_team_form(state),
            )),
            t,
        ));
    } else {
        let mut grid = el()
            .key("merchant-team-grid")
            .w_full()
            .auto_fit_columns(280.0)
            .gap(12.0);
        for member in members {
            let id = member.id;
            grid = grid.child(
                col()
                    .key(format!("merchant-team-{id}"))
                    .w_full()
                    .min_w(0.0)
                    .padding(14.0)
                    .gap(12.0)
                    .radius(16.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(12.0)
                            .child(
                                el().size(40.0, 40.0)
                                    .radius(20.0)
                                    .center()
                                    .shrink()
                                    .fill(t.control_strong)
                                    .border(1.0, t.panel_border)
                                    .border_layout()
                                    .child(
                                        text(initials(&member.name))
                                            .font(theme::CARD_TITLE)
                                            .color(t.text),
                                    ),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(member.name.clone())
                                            .font(theme::CARD_TITLE)
                                            .color(t.text)
                                            .truncate(),
                                    )
                                    .child(
                                        text(member.role.label())
                                            .font(theme::CAPTION)
                                            .color(t.text_secondary),
                                    ),
                            )
                            .child(merchant_ui::badge(
                                if member.active { "Activo" } else { "Inactivo" },
                                if member.active { Tone::Success } else { Tone::Neutral },
                                t,
                            )),
                    )
                    .child(merchant_ui::divider(t))
                    .child(
                        row()
                            .w_full()
                            .flex_wrap()
                            .gap(8.0)
                            .child(op_button(
                                format!("merchant-team-toggle-{id}"),
                                if member.active { "Desactivar" } else { "Activar" },
                                &REPEAT_ICON,
                                false,
                                t,
                                move |state| toggle_team_member(state, id),
                            ))
                            .child(op_button(
                                format!("merchant-team-delete-{id}"),
                                "Quitar",
                                &TRASH_ICON,
                                false,
                                t,
                                move |state| delete_team_member(state, id),
                            )),
                    ),
            );
        }
        body = body.child(grid);
    }
    panel_shell("panel-left", t).child(body)
}

// ---------------------------------------------------------------------------
// Analíticas
// ---------------------------------------------------------------------------

pub fn analytics_panel(s: &State, t: &Tokens) -> El {
    let Some(business_idx) = owned_business_index(s) else { return business_setup_panel(s, t); };
    let businesses = catalog::businesses();
    let business = businesses.get(business_idx);
    let business_name = business.map(|b| b.name.clone()).unwrap_or_default();
    let orders: Vec<&crate::shop::PlacedOrder> = s
        .orders
        .iter()
        .filter(|order| {
            order.items.iter().any(|item| {
                item.resolved_index()
                    .is_some_and(|idx| owns_product(s, idx))
            })
        })
        .collect();
    let mut revenue = 0i64;
    let mut units = 0i64;
    let mut product_totals: Vec<(String, i64, i64)> = Vec::new();
    for order in &orders {
        for item in &order.items {
            if let Some(idx) = item.resolved_index()
                && let Some(product) = catalog::products().get(idx)
                && owns_product(s, idx)
            {
                let line = item.unit_price * item.qty as i64;
                revenue += line;
                units += item.qty as i64;
                if let Some(entry) = product_totals.iter_mut().find(|(n, _, _)| n == &product.name) {
                    entry.1 += item.qty as i64;
                    entry.2 += line;
                } else {
                    product_totals.push((product.name.to_string(), item.qty as i64, line));
                }
            }
        }
    }
    product_totals.sort_by(|a, b| b.2.cmp(&a.2));
    let cloud_orders = s.cloud.order_queues[0].items.len();
    let cloud_revenue: i64 = s.cloud.order_queues[0].items.iter().map(|o| o.total).sum();
    let (display_orders, display_revenue, display_avg) = if orders.is_empty() && cloud_orders > 0 {
        (
            cloud_orders,
            cloud_revenue,
            cloud_revenue / cloud_orders as i64,
        )
    } else {
        (
            orders.len(),
            revenue,
            if orders.is_empty() { 0 } else { revenue / orders.len() as i64 },
        )
    };
    let avg = display_avg;
    let local_products = s
        .merchant
        .products
        .iter()
        .filter(|p| p.business_idx == business_idx)
        .count();
    let active_promos = s
        .merchant
        .promotions
        .iter()
        .filter(|p| p.business_idx == business_idx && p.active)
        .count();
    let open_days = hours_for(s, business_idx).iter().filter(|h| h.open).count();
    let source = if orders.is_empty() && cloud_orders > 0 {
        "Pedidos en línea de la API"
    } else {
        "Pedidos reales de esta sesión"
    };

    let mut body = page_scroll("merchant-analytics-scroll").child(merchant_ui::page_header(
        "merchant-analytics-header",
        "ANALÍTICAS",
        "Analíticas",
        format!("{business_name} · {source}"),
        None,
        t,
    ));
    body = body.child(merchant_ui::metric_grid(
        "merchant-analytics-kpis",
        [
            Metric {
                key: "merchant-analytics-orders",
                eyebrow: "PEDIDOS",
                value: display_orders.to_string(),
                detail: if orders.is_empty() && cloud_orders > 0 {
                    "En línea".to_string()
                } else {
                    "En esta sesión".to_string()
                },
                icon: &ORDERS_ICON,
            },
            Metric {
                key: "merchant-analytics-revenue",
                eyebrow: "INGRESOS",
                value: format_price(display_revenue),
                detail: "Pedidos del negocio".to_string(),
                icon: &BANKNOTE_ICON,
            },
            Metric {
                key: "merchant-analytics-avg",
                eyebrow: "TICKET PROMEDIO",
                value: format_price(avg),
                detail: format!("{units} unidades vendidas"),
                icon: &ACTIVITY_ICON,
            },
            Metric {
                key: "merchant-analytics-catalog",
                eyebrow: "CATÁLOGO LOCAL",
                value: local_products.to_string(),
                detail: format!("{active_promos} promos · {open_days} días abiertos"),
                icon: &PRODUCTS_ICON,
            },
        ],
        t,
    ));

    let mut top_card = merchant_ui::surface("merchant-analytics-top-card", t).child(
        merchant_ui::section_bar(
            "merchant-analytics-top-header",
            "Más vendidos",
            format!("{} productos", product_totals.len()),
            None,
            t,
        ),
    );
    if product_totals.is_empty() {
        top_card = top_card.child(merchant_ui::empty_state(
            "merchant-analytics-empty",
            &STAR_ICON,
            if cloud_orders > 0 {
                "Detalle por producto en línea"
            } else {
                "Sin ventas todavía"
            },
            if cloud_orders > 0 {
                "Los totales de pedidos en línea se cargaron desde la API. El desglose por producto se habilitará con el detalle de pedidos."
            } else {
                "Cuando se confirmen pedidos de este negocio, aquí verás los productos más vendidos y los ingresos reales."
            },
            None,
            t,
        ));
    } else {
        let top_total = product_totals
            .iter()
            .map(|(_, _, total)| *total)
            .max()
            .unwrap_or(1)
            .max(1);
        for (idx, (name, qty, total)) in product_totals.iter().take(8).enumerate() {
            if idx > 0 {
                top_card = top_card.child(merchant_ui::divider(t));
            }
            let share = ((*total as f32 / top_total as f32).clamp(0.0, 1.0) * 100.0).round() as i32;
            top_card = top_card.child(
                row()
                    .key(format!("merchant-analytics-top-{idx}"))
                    .w_full()
                    .center_y()
                    .gap(12.0)
                    .padding(12.0)
                    .child(
                        el().size(28.0, 28.0)
                            .radius(9.0)
                            .center()
                            .shrink()
                            .fill(if idx == 0 { t.accent_soft } else { t.control_strong })
                            .child(
                                text(format!("{}", idx + 1))
                                    .font(theme::CHIP_TITLE)
                                    .color(if idx == 0 { t.accent_text } else { t.text_secondary }),
                            ),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(4.0)
                            .child(
                                text(name.clone())
                                    .font(theme::CARD_TITLE)
                                    .color(t.text)
                                    .truncate(),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .gap(8.0)
                                    .child(
                                        el()
                                            .h(4.0)
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .radius(2.0)
                                            .fill(t.control_strong)
                                            .child(
                                                el()
                                                    .h(4.0)
                                                    .w_frac(share as f32 / 100.0)
                                                    .radius(2.0)
                                                    .fill(t.accent),
                                            ),
                                    )
                                    .child(
                                        text(format!("{qty} vendidos"))
                                            .font(theme::CHIP_SUB)
                                            .color(t.text_secondary),
                                    ),
                            ),
                    )
                    .child(
                        text(format_price(*total))
                            .font(theme::PRICE)
                            .color(t.text),
                    ),
            );
        }
    }
    body = body
        .child(top_card)
        .child(merchant_ui::info_note(
            "Las métricas salen únicamente de pedidos reales de esta sesión y del catálogo local; no hay cifras inventadas.",
            t,
        ));
    panel_shell("panel-left", t).child(body)
}

// ---------------------------------------------------------------------------
// Modals: promotions, hours, team, business profile
// ---------------------------------------------------------------------------

fn modal_field(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    edit: &TextEdit,
    bind: fn(&mut State) -> Option<&mut TextEdit>,
    t: &Tokens,
) -> El {
    merchant_ui::field(key, label, placeholder, edit, bind, false, t)
}

fn modal_shell(
    key: &'static str,
    eyebrow: &'static str,
    title: &'static str,
    glyph: &'static rune::Icon,
    width: f32,
    close_key: &'static str,
    close_fn: fn(&mut State),
    t: &Tokens,
) -> El {
    merchant_ui::modal_shell(key, eyebrow, title, glyph, width, close_key, close_fn, t)
}

fn toggle_draft_featured(state: &mut State) {
    if let Some(draft) = state.merchant.draft.as_mut() {
        draft.featured = !draft.featured;
    }
}

fn toggle_draft_track_stock(state: &mut State) {
    if let Some(draft) = state.merchant.draft.as_mut() {
        draft.track_stock = !draft.track_stock;
    }
}

fn modal_error(key: &'static str, error: &str, t: &Tokens) -> El {
    merchant_ui::modal_error(key, error, t)
}

fn modal_actions(
    cancel_key: &'static str,
    cancel_label: &'static str,
    cancel: impl Fn(&mut State) + 'static,
    save_key: &'static str,
    save_label: &'static str,
    save: impl Fn(&mut State) + 'static,
    t: &Tokens,
) -> El {
    merchant_ui::modal_actions(cancel_key, cancel_label, cancel, save_key, save_label, save, t)
}

fn modal_scrim(key: &'static str, dialog: El, t: &Tokens) -> El {
    row()
        .key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(dialog)
}

pub fn promo_form(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.merchant.promo_draft.as_ref() else {
        return col();
    };
    let title = if draft.editing.is_some() {
        "Editar promoción"
    } else {
        "Nueva promoción"
    };
    let mut body = modal_shell(
        "merchant-promo-form",
        "PROMOCIONES",
        title,
        &TAG_ICON,
        480.0,
        "promo-close",
        close_promo_form,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(modal_error("promo-error", error, t));
    }
    let mut kinds = row().key("promo-kinds").w_full().gap(8.0);
    for kind in [PromoKind::Percent, PromoKind::Fixed, PromoKind::FreeDelivery] {
        let active = draft.kind == kind;
        kinds = kinds.child(interactive(
            row()
                .key(format!("promo-kind-{}", kind.code()))
                .role("radio")
                .label(kind.label())
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(34.0)
                .px(11.0)
                .radius(17.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent_border } else { t.control_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| {
                    if let Some(draft) = state.merchant.promo_draft.as_mut() {
                        draft.kind = kind;
                    }
                })
                .child(
                    text(kind.label())
                        .font(theme::CHIP_TITLE)
                        .color(if active { t.on_accent } else { t.text }),
                ),
        ));
    }
    body = body
        .child(modal_field(
            "promo-code",
            "Código",
            "Ej. BIENVENIDO10",
            &draft.code,
            |state| state.merchant.promo_draft.as_mut().map(|d| &mut d.code),
            t,
        ))
        .child(kinds)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .child(modal_field(
                            "promo-value",
                            if draft.kind == PromoKind::Percent {
                                "Porcentaje (%)"
                            } else {
                                "Valor (₡)"
                            },
                            "10",
                            &draft.value,
                            |state| state.merchant.promo_draft.as_mut().map(|d| &mut d.value),
                            t,
                        )),
                )
                .child(
                    col()
                        .grow(1.0)
                        .child(modal_field(
                            "promo-min",
                            "Mínimo de pedido (₡)",
                            "0",
                            &draft.min_order,
                            |state| state.merchant.promo_draft.as_mut().map(|d| &mut d.min_order),
                            t,
                        )),
                ),
        )
        .child(modal_actions(
            "promo-cancel",
            "Cancelar",
            close_promo_form,
            "promo-save",
            "Guardar promoción",
            save_promo,
            t,
        ));
    modal_scrim("promo-scrim", body, t)
}

pub fn hours_form(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.merchant.hours_draft.as_ref() else {
        return col();
    };
    let day_label = WEEKDAYS.get(draft.day as usize).copied().unwrap_or("Día");
    let mut body = modal_shell(
        "merchant-hours-form",
        "HORARIO",
        "Editar horario",
        &CLOCK_ICON,
        440.0,
        "hours-close",
        close_hours_edit,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(modal_error("hours-error", error, t));
    }
    body = body
        .child(
            text(day_label)
                .font(theme::CARD_TITLE)
                .color(t.text_secondary),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .child(modal_field(
                            "hours-from",
                            "Apertura",
                            "09:00",
                            &draft.from,
                            |state| state.merchant.hours_draft.as_mut().map(|d| &mut d.from),
                            t,
                        )),
                )
                .child(
                    col()
                        .grow(1.0)
                        .child(modal_field(
                            "hours-to",
                            "Cierre",
                            "18:00",
                            &draft.to,
                            |state| state.merchant.hours_draft.as_mut().map(|d| &mut d.to),
                            t,
                        )),
                ),
        )
        .child(modal_actions(
            "hours-cancel",
            "Cancelar",
            close_hours_edit,
            "hours-save",
            "Guardar horario",
            save_hours_edit,
            t,
        ));
    modal_scrim("hours-scrim", body, t)
}

pub fn team_form(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.merchant.team_draft.as_ref() else {
        return col();
    };
    let Some(business_idx) = owned_business_index(s) else { return business_setup_panel(s, t); };
    let mut body = modal_shell(
        "merchant-team-form",
        "EQUIPO",
        "Agregar integrante",
        &CUSTOMERS_ICON,
        460.0,
        "team-close",
        close_team_form,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(modal_error("team-error", error, t));
    }
    let mut roles = row().key("team-roles").w_full().gap(8.0);
    for role in [TeamRole::Owner, TeamRole::Manager, TeamRole::Staff] {
        let active = draft.role == role;
        roles = roles.child(interactive(
            row()
                .key(format!("team-role-{}", role.code()))
                .role("radio")
                .label(role.label())
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(34.0)
                .px(11.0)
                .radius(17.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent_border } else { t.control_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| {
                    if let Some(draft) = state.merchant.team_draft.as_mut() {
                        draft.role = role;
                    }
                })
                .child(
                    text(role.label())
                        .font(theme::CHIP_TITLE)
                        .color(if active { t.on_accent } else { t.text }),
                ),
        ));
    }
    body = body
        .child(modal_field(
            "team-name",
            "Nombre",
            "Ej. María Fernández",
            &draft.name,
            |state| state.merchant.team_draft.as_mut().map(|d| &mut d.name),
            t,
        ))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Rol").font(theme::CARD_TITLE).color(t.text))
                .child(roles),
        )
        .child(modal_actions(
            "team-cancel",
            "Cancelar",
            close_team_form,
            "team-save",
            "Agregar",
            move |state| save_team_member(state, business_idx),
            t,
        ));
    modal_scrim("team-scrim", body, t)
}

pub fn business_edit_form(s: &State, t: &Tokens) -> El {
    if !s.merchant.business_edit_open {
        return col();
    }
    let draft = &s.merchant.business_draft;
    let mut body = modal_shell(
        "merchant-business-form",
        "NEGOCIO",
        "Editar negocio",
        &STORE_ICON,
        600.0,
        "business-edit-close",
        close_edit_business,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(modal_error("business-edit-error", error, t));
    }
    let mut fields = col().w_full().gap(14.0).child(
        text("Identidad")
            .font(theme::EYEBROW)
            .color(t.text_secondary),
    );
    fields = fields
        .child(modal_field(
            "business-edit-name",
            "Nombre del negocio",
            "Ej. Soda La Marina",
            &draft.name,
            |state| Some(&mut state.merchant.business_draft.name),
            t,
        ))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col().grow(1.0).min_w(150.0).child(modal_field(
                        "business-edit-category",
                        "Categoría",
                        "Ej. Restaurantes",
                        &draft.category,
                        |state| Some(&mut state.merchant.business_draft.category),
                        t,
                    )),
                )
                .child(
                    col().grow(1.0).min_w(150.0).child(modal_field(
                        "business-edit-address",
                        "Dirección",
                        "Ej. Avenida 2, Limón centro",
                        &draft.address,
                        |state| Some(&mut state.merchant.business_draft.address),
                        t,
                    )),
                ),
        )
        .child(
            text("Ubicación real")
                .font(theme::EYEBROW)
                .color(t.text_secondary),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col().grow(1.0).min_w(140.0).child(modal_field(
                        "business-edit-lat",
                        "Latitud",
                        "9.9907",
                        &draft.lat,
                        |state| Some(&mut state.merchant.business_draft.lat),
                        t,
                    )),
                )
                .child(
                    col().grow(1.0).min_w(140.0).child(modal_field(
                        "business-edit-lng",
                        "Longitud",
                        "-83.0359",
                        &draft.lng,
                        |state| Some(&mut state.merchant.business_draft.lng),
                        t,
                    )),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .flex_wrap()
                .gap(10.0)
                .child(
                    text("Busca la dirección o ajusta las coordenadas reales del negocio.")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .wrap()
                        .grow(1.0)
                        .min_w(160.0),
                )
                .child(op_button(
                    "business-edit-geocode".to_string(),
                    "Buscar dirección",
                    &MAP_PIN_ICON,
                    false,
                    t,
                    |state| crate::cloud::geocode_business(state),
                )),
        )
        .child(
            el()
                .w_full()
                .radius(14.0)
                .clip_rounded(14.0)
                .child(location::map_panel(s, t, false)),
        );
    body = body
        .child(
            col()
                .w_full()
                .max_h(500.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(14.0)
                .pr(4.0)
                .child(fields),
        )
        .child(modal_actions(
            "business-edit-cancel",
            "Cancelar",
            close_edit_business,
            "business-edit-save",
            "Guardar cambios",
            create_business,
            t,
        ));
    modal_scrim("business-edit-scrim", body, t)
}

/// Local merchant category manager shown in the Productos page.
pub fn category_manager(s: &State, business_idx: usize, t: &Tokens) -> El {
    let cats = categories_for(s, business_idx);
    let mut out = merchant_ui::surface("merchant-category-manager", t).child(
        merchant_ui::section_bar(
            "merchant-category-header",
            "Categorías propias",
            format!(
                "{} {}",
                cats.len(),
                if cats.len() == 1 { "categoría" } else { "categorías" }
            ),
            Some(op_button(
                "merchant-category-add".to_string(),
                "Nueva categoría",
                &PLUS_ICON,
                false,
                t,
                move |state| open_new_category(state, business_idx),
            )),
            t,
        ),
    );
    if cats.is_empty() {
        out = out.child(
            text("Crea categorías propias para organizar tus productos locales (ej. Casados, Promociones).")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        );
    } else {
        let mut list = el()
            .key("merchant-category-list")
            .w_full()
            .auto_fit_columns(240.0)
            .gap(8.0);
        for cat in cats {
            let id = cat.id;
            list = list.child(
                row()
                    .key(format!("merchant-category-{id}"))
                    .w_full()
                    .min_w(0.0)
                    .h(44.0)
                    .padding(6.0)
                    .pl(12.0)
                    .gap(6.0)
                    .radius(12.0)
                    .center_y()
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text(cat.name.clone())
                            .font(theme::CHIP_TITLE)
                            .color(t.text)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(merchant_ui::icon_button(
                        format!("merchant-category-edit-{id}"),
                        "Editar",
                        &EDIT_ICON,
                        t,
                        move |state| open_edit_category(state, id),
                    ))
                    .child(merchant_ui::icon_button(
                        format!("merchant-category-delete-{id}"),
                        "Eliminar",
                        &TRASH_ICON,
                        t,
                        move |state| delete_category(state, id),
                    )),
            );
        }
        out = out.child(list);
    }
    out
}

pub fn category_form(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.merchant.category_draft.as_ref() else {
        return col();
    };
    let title = if draft.editing.is_some() {
        "Renombrar categoría"
    } else {
        "Nueva categoría"
    };
    let mut body = modal_shell(
        "merchant-category-form",
        "CATEGORÍAS",
        title,
        &TAG_ICON,
        440.0,
        "category-close",
        close_category_form,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(modal_error("category-error", error, t));
    }
    body = body
        .child(modal_field(
            "category-name",
            "Nombre de la categoría",
            "Ej. Casados",
            &draft.name,
            |state| state.merchant.category_draft.as_mut().map(|d| &mut d.name),
            t,
        ))
        .child(merchant_ui::info_note(
            "Al renombrar se actualizan los productos locales de esa categoría; al eliminarla pasan a Varios.",
            t,
        ))
        .child(modal_actions(
            "category-cancel",
            "Cancelar",
            close_category_form,
            "category-save",
            "Guardar categoría",
            save_category,
            t,
        ));
    modal_scrim("category-scrim", body, t)
}
