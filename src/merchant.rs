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
    TAG_ICON, TRASH_ICON, X_ICON,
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
            let lat = if b.lat.is_finite() && b.lat != 0.0 {
                b.lat
            } else {
                9.9907
            };
            let lng = if b.lng.is_finite() && b.lng != 0.0 {
                b.lng
            } else {
                -83.0359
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
        if !p.available || (p.track_stock && p.stock == 0) {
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
    let lat_text = state.merchant.business_draft.lat.text.trim().to_string();
    let lng_text = state.merchant.business_draft.lng.text.trim().to_string();
    let parse_coord = |raw: &str| -> Option<f32> {
        let cleaned = raw.replace(',', ".");
        cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
    };
    let (lat, lng) = match (parse_coord(&lat_text), parse_coord(&lng_text)) {
        (Some(lat), Some(lng)) => {
            if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
                state.merchant.business_draft.error =
                    Some("La latitud debe estar entre -90 y 90 y la longitud entre -180 y 180.".to_string());
                return;
            }
            (lat, lng)
        }
        _ if state.merchant.editing_business.is_some() => {
            let pos = state.merchant.editing_business.unwrap_or(0);
            let (lat, lng) = state
                .merchant
                .local_businesses
                .get(pos)
                .map(|b| (b.lat, b.lng))
                .unwrap_or((0.0, 0.0));
            (lat, lng)
        }
        _ => {
            state.merchant.business_draft.error =
                Some("Configura la ubicación del negocio: busca la dirección o ingresa latitud y longitud.".to_string());
            return;
        }
    };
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
    state.merchant.map_center = Some((b.lat, b.lng));
    state.merchant.map_zoom = 15;
    state.merchant.map_pan = (0.0, 0.0);
}

pub fn close_edit_business(state: &mut State) {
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
    }
}

pub fn business_paused(state: &State) -> bool {
    owned_business_index(state)
        .and_then(|idx| idx.checked_sub(catalog::business_base()))
        .and_then(|pos| state.merchant.local_businesses.get(pos))
        .is_some_and(|b| b.paused)
}

pub fn open_new(state: &mut State, business_idx: usize) {
    if owned_business_index(state) != Some(business_idx) { return; }
    let category = state.merchant.products.iter()
        .find(|p| p.business_idx == business_idx)
        .map(|p| p.category.clone())
        .unwrap_or_else(|| "Varios".to_string());
    state.merchant.draft = Some(ProductDraft {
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
        available: true,
        error: None,
    });
}

pub fn open_edit(state: &mut State, id: u32) {
    let Some(owner) = owned_business_index(state) else { return; };
    let Some(product) = state.merchant.products.iter().find(|p| p.id == id && p.business_idx == owner).cloned() else {
        return;
    };
    state.merchant.draft = Some(ProductDraft {
        editing: Some(id),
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
    state.merchant.draft = None;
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
    if name.chars().count() > 80 {
        draft.error = Some("El nombre admite hasta 80 caracteres.".to_string());
        return;
    }
    let digits: String = draft
        .price
        .text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let Ok(price) = digits.parse::<i64>() else {
        draft.error = Some("Ingresa un precio válido en colones.".to_string());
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
    if category.chars().count() > 60 {
        draft.error = Some("La categoría admite hasta 60 caracteres.".to_string());
        return;
    }
    let editing = draft.editing;
    let business_idx = draft.business_idx;
    let description = draft.description.text.trim().to_string();
    if description.chars().count() > 400 {
        draft.error = Some("La descripción admite hasta 400 caracteres.".to_string());
        return;
    }
    if editing.is_none() && product_count >= 256 {
        draft.error = Some("El catálogo local alcanzó el máximo de 256 productos.".to_string());
        return;
    }
    let sku = draft.sku.text.trim().to_string();
    if sku.chars().count() > 40 {
        draft.error = Some("El SKU admite hasta 40 caracteres.".to_string());
        return;
    }
    let stock_digits: String = draft
        .stock
        .text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let stock = if stock_digits.is_empty() {
        0
    } else {
        match stock_digits.parse::<u32>() {
            Ok(v) if v <= 1_000_000 => v,
            _ => {
                draft.error = Some("El inventario debe estar entre 0 y 1.000.000.".to_string());
                return;
            }
        }
    };
    let track_stock = draft.track_stock;
    let featured = draft.featured;
    let image_url = draft.image_url.text.trim().to_string();
    if image_url.chars().count() > 500 {
        draft.error = Some("La URL de imagen admite hasta 500 caracteres.".to_string());
        return;
    }
    let available = draft.available;

    if let Some(id) = editing {
        if let Some(product) = state.merchant.products.iter_mut().find(|p| p.id == id && p.business_idx == owner) {
            product.name = name;
            product.description = description;
            product.category = category;
            product.price = price;
            product.available = available;
            product.sku = sku;
            product.track_stock = track_stock;
            product.stock = stock;
            product.featured = featured;
            product.image_url = image_url;
        }
    } else {
        let id = state.merchant.next_id.max(1);
        state.merchant.next_id = id + 1;
        state.merchant.products.push(MerchantProduct {
            id,
            business_idx,
            name,
            description,
            category,
            price,
            available,
            sku,
            track_stock,
            stock,
            featured,
            image_url,
        });
    }
    state.merchant.draft = None;
    sync_catalog(state);
}

/// Modal product form for the selected merchant business.
pub fn product_form(s: &State, t: &Tokens, window_h: f32) -> El {
    let Some(draft) = s.merchant.draft.as_ref() else {
        return col();
    };
    let editing = draft.editing.is_some();
    let title = if editing { "Editar producto" } else { "Nuevo producto" };

    let availability = interactive(
        row()
            .key("merchant-product-available")
            .role("switch")
            .label("Disponible")
            .checked(draft.available)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(38.0)
            .px(12.0)
            .gap(8.0)
            .radius(19.0)
            .center_y()
            .fill(if draft.available { t.accent_soft } else { t.control })
            .border(
                1.0,
                if draft.available { t.accent_border } else { t.control_border },
            )
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                if let Some(draft) = state.merchant.draft.as_mut() {
                    draft.available = !draft.available;
                }
            })
            .child(
                el().size(18.0, 18.0)
                    .radius(9.0)
                    .center()
                    .fill(if draft.available { t.accent } else { t.control_strong })
                    .child(if draft.available {
                        icon(&CHECK_ICON, 11.0).color(t.on_accent)
                    } else {
                        el()
                    }),
            )
            .child(
                text("Disponible para venta")
                    .font(theme::TAB_LABEL)
                    .color(t.text),
            ),
    );

    let close = merchant_ui::icon_button(
        "merchant-product-close",
        "Cerrar",
        &X_ICON,
        t,
        close_form,
    );
    let cancel = merchant_ui::button(
        "merchant-product-cancel",
        "Cancelar",
        None,
        false,
        t,
        close_form,
    );
    let save_label = if editing { "Guardar producto" } else { "Crear producto" };
    let save_button = crate::ui::button_tx(
        "merchant-product-save", save_label, None, crate::ui::ButtonTone::Primary,
        crate::ui::ButtonSize::Regular, None, t, |state, tx| {
            save(state);
            if state.merchant.draft.is_none() {
                crate::toasts::push(state, tx, "Producto guardado", crate::toasts::ToastKind::Success);
            }
        },
    ).default_button();

    let mut body = col()
        .key("merchant-product-form")
        .role("dialog")
        .label(title)
        .w(560.0)
        .max_w(600.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(crate::ui::DIALOG_RADIUS)
        .modal_tx(true, |state: &mut State, _tx| close_form(state))
        .on_escape(|state: &mut State, _tx| close_form(state))
        .padding(22.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .center_y()
                        .gap(12.0)
                        .child(merchant_ui::icon_tile(&PRODUCTS_ICON, 36.0, t))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(if editing { "CATÁLOGO" } else { "NUEVO" })
                                        .font(theme::EYEBROW)
                                        .color(t.text_secondary),
                                )
                                .child(
                                    text(title)
                                        .font(theme::SECTION_TITLE)
                                        .color(t.text)
                                        .truncate(),
                                ),
                        ),
                )
                .child(close),
        );

    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error("merchant-product-error", error, t));
    }

    let mut fields = col().w_full().gap(14.0).child(
        text("Información")
            .font(theme::EYEBROW)
            .color(t.text_secondary),
    );
    fields = fields
        .child(merchant_ui::field(
            "merchant-product-name",
            "Nombre",
            "Ej. Casado especial",
            &draft.name,
            |state| state.merchant.draft.as_mut().map(|d| &mut d.name),
            false,
            t,
        ))
        .child(merchant_ui::field(
            "merchant-product-description",
            "Descripción",
            "Ingredientes, acompañantes o detalles",
            &draft.description,
            |state| state.merchant.draft.as_mut().map(|d| &mut d.description),
            true,
            t,
        ))
        .child(
            text("Precio y categoría")
                .font(theme::EYEBROW)
                .color(t.text_secondary),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col().grow(1.0).min_w(150.0).child(merchant_ui::field(
                        "merchant-product-price",
                        "Precio (₡)",
                        "4000",
                        &draft.price,
                        |state| state.merchant.draft.as_mut().map(|d| &mut d.price),
                        false,
                        t,
                    )),
                )
                .child(
                    col().grow(1.0).min_w(150.0).child(merchant_ui::field(
                        "merchant-product-category",
                        "Categoría del negocio",
                        "Ej. Casados",
                        &draft.category,
                        |state| state.merchant.draft.as_mut().map(|d| &mut d.category),
                        false,
                        t,
                    )),
                ),
        )
        .child(
            text("Imagen")
                .font(theme::EYEBROW)
                .color(t.text_secondary),
        )
        .child(merchant_ui::field(
            "merchant-product-image",
            "URL de imagen (opcional)",
            "https://...",
            &draft.image_url,
            |state| state.merchant.draft.as_mut().map(|d| &mut d.image_url),
            false,
            t,
        ))
        .child(
            text("Inventario y visibilidad")
                .font(theme::EYEBROW)
                .color(t.text_secondary),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col().grow(1.0).min_w(150.0).child(merchant_ui::field(
                        "merchant-product-sku",
                        "SKU (opcional)",
                        "Ej. CAS-001",
                        &draft.sku,
                        |state| state.merchant.draft.as_mut().map(|d| &mut d.sku),
                        false,
                        t,
                    )),
                )
                .child(
                    col().grow(1.0).min_w(150.0).child(merchant_ui::field(
                        "merchant-product-stock",
                        "Inventario",
                        "0",
                        &draft.stock,
                        |state| state.merchant.draft.as_mut().map(|d| &mut d.stock),
                        false,
                        t,
                    )),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(availability)
                .child(toggle_field(
                    "merchant-product-featured",
                    "Destacado",
                    draft.featured,
                    t,
                    toggle_draft_featured,
                ))
                .child(toggle_field(
                    "merchant-product-track-stock",
                    "Controlar inventario",
                    draft.track_stock,
                    t,
                    toggle_draft_track_stock,
                )),
        );

    body = body
        .child(
            col()
                .w_full()
                .max_h((window_h - 228.0).min(500.0))
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(14.0)
                .pr(4.0)
                .child(fields),
        )
        .child(merchant_ui::divider(t))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .flex_wrap()
                .gap(8.0)
                .child(cancel)
                .child(save_button),
        );

    row()
        .key("merchant-product-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(body)
}

/// Local product management card.
pub fn local_product_row(product: &MerchantProduct, t: &Tokens) -> El {
    let id = product.id;
    let available = product.available;
    let sold_out = product.track_stock && product.stock == 0;
    let tone = if !available {
        Tone::Neutral
    } else if sold_out {
        Tone::Warning
    } else {
        Tone::Success
    };
    let status_label = if !available {
        "Oculto"
    } else if sold_out {
        "Agotado"
    } else {
        "Disponible"
    };
    let mut meta = row()
        .w_full()
        .flex_wrap()
        .center_y()
        .gap(6.0)
        .child(
            text(format!(
                "{} · {}",
                product.category,
                format_price(product.price)
            ))
            .font(theme::CHIP_SUB)
            .color(t.text_secondary)
            .truncate(),
        );
    if !product.sku.is_empty() {
        meta = meta.child(merchant_ui::meta_chip(
            &TAG_ICON,
            format!("SKU {}", product.sku),
            t,
        ));
    }
    if product.track_stock {
        meta = meta.child(merchant_ui::meta_chip(
            &PRODUCTS_ICON,
            format!("Stock {}", product.stock),
            t,
        ));
    }
    if product.featured {
        meta = meta.child(merchant_ui::badge("Destacado", Tone::Accent, t));
    }

    col()
        .key(format!("merchant-local-product-{id}"))
        .w_full()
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
                    el().size(52.0, 52.0)
                        .radius(12.0)
                        .fill(t.accent_soft)
                        .center()
                        .shrink()
                        .child(icon(&PRODUCTS_ICON, 20.0).color(t.accent_text)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            text(product.name.clone())
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(meta),
                )
                .child(merchant_ui::badge(status_label, tone, t)),
        )
        .child(merchant_ui::divider(t))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(action_pill(
                    format!("merchant-toggle-{id}"),
                    if available { "Ocultar" } else { "Mostrar" },
                    &EDIT_ICON,
                    t,
                    move |state| toggle_available(state, id),
                ))
                .child(action_pill(
                    format!("merchant-edit-{id}"),
                    "Editar",
                    &EDIT_ICON,
                    t,
                    move |state| open_edit(state, id),
                ))
                .child(action_pill(
                    format!("merchant-delete-{id}"),
                    "Eliminar",
                    &TRASH_ICON,
                    t,
                    move |state| delete(state, id),
                )),
        )
}

fn action_pill(
    key: String,
    label: &'static str,
    glyph: &'static rune::Icon,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    merchant_ui::button(key, label, Some(glyph), false, t, on_press)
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
    let draft = &s.merchant.business_draft;

    let field = |key: &'static str,
                 label: &'static str,
                 placeholder: &'static str,
                 edit: &TextEdit,
                 bind: fn(&mut State) -> Option<&mut TextEdit>| {
        merchant_ui::field(key, label, placeholder, edit, bind, false, t)
    };

    let identity = merchant_ui::surface("business-identity-card", t)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(merchant_ui::icon_tile(&STORE_ICON, 36.0, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text("Identidad").font(theme::PANEL_TITLE).color(t.text))
                        .child(
                            text("Nombre, categoría y dirección visibles para el Cliente.")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                ),
        )
        .child(field(
            "business-name",
            "Nombre del negocio",
            "Ej. Soda La Marina",
            &draft.name,
            |state| Some(&mut state.merchant.business_draft.name),
        ))
        .child(field(
            "business-category",
            "Categoría",
            "Ej. Restaurantes",
            &draft.category,
            |state| Some(&mut state.merchant.business_draft.category),
        ))
        .child(field(
            "business-address",
            "Dirección",
            "Ej. Avenida 2, 150 m norte del parque",
            &draft.address,
            |state| Some(&mut state.merchant.business_draft.address),
        ))
        .child(merchant_ui::info_note(
            "El Cliente podrá descubrir tu negocio y comprar tus productos desde el catálogo.",
            t,
        ));

    let location_card = merchant_ui::surface("business-location-card", t)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(merchant_ui::icon_tile(&MAP_PIN_ICON, 36.0, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text("Ubicación real")
                                .font(theme::PANEL_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text("Arrastra el mapa para moverte, usa Ctrl + scroll o +/− para el zoom y toca para fijar el punto.")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(140.0)
                        .child(field(
                            "business-lat",
                            "Latitud",
                            "9.9907",
                            &draft.lat,
                            |state| Some(&mut state.merchant.business_draft.lat),
                        )),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(140.0)
                        .child(field(
                            "business-lng",
                            "Longitud",
                            "-83.0359",
                            &draft.lng,
                            |state| Some(&mut state.merchant.business_draft.lng),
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
                    text("Busca la dirección o ingresa latitud/longitud.")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .wrap()
                        .grow(1.0)
                        .min_w(160.0),
                )
                .child(op_button(
                    "business-geocode".to_string(),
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

    let submit = interactive(
        row()
            .key("business-create")
            .role("button")
            .label("Crear mi negocio")
            .focusable(true)
            .press_on_return()
            .default_button()
            .focus_ring(2.0, 2.0, t.focus)
            .h(44.0)
            .px(18.0)
            .radius(22.0)
            .center_y()
            .shrink()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| create_business(state))
            .child(text("Crear mi negocio").font(theme::BUTTON).color(t.on_accent)),
    );

    let mut form = col()
        .key("business-setup")
        .w_full()
        .max_w(980.0)
        .gap(18.0)
        .child(merchant_ui::page_header(
            "business-setup-header",
            "PRIMEROS PASOS",
            "Abre tu negocio en LUMON",
            "Crea el negocio de tu cuenta para publicar tu catálogo. El Cliente podrá verlo y comprar tus productos.",
            None,
            t,
        ));

    if let Some(error) = &draft.error {
        form = form.child(merchant_ui::modal_error("business-setup-error", error, t));
    }

    let columns = row()
        .w_full()
        .flex_wrap()
        .items_start()
        .gap(14.0)
        .child(col().grow(1.0).min_w(300.0).child(identity))
        .child(col().grow(1.15).min_w(360.0).child(location_card));

    form = form.child(columns).child(
        row()
            .w_full()
            .flex_wrap()
            .center_y()
            .justify_between()
            .gap(12.0)
            .child(
                text("Puedes ajustar estos datos después desde Ubicaciones.")
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary)
                    .wrap()
                    .grow(1.0)
                    .min_w(180.0),
            )
            .child(submit),
    );

    let scroll = col()
        .key("business-setup-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(20.0)
        .px(4.0)
        .pt(4.0)
        .pb(8.0)
        .child(form);

    panel_shell("panel-left", t).child(scroll)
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
    let cloud_orders = s.cloud.merchant_orders.len();
    let cloud_revenue: i64 = s.cloud.merchant_orders.iter().map(|o| o.total).sum();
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

fn toggle_field(
    key: &'static str,
    label: &'static str,
    checked: bool,
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    interactive(
        row()
            .key(key)
            .role("switch")
            .label(label)
            .checked(checked)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(38.0)
            .px(12.0)
            .gap(8.0)
            .radius(19.0)
            .center_y()
            .fill(if checked { t.accent_soft } else { t.control })
            .border(1.0, if checked { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| on_press(state))
            .child(
                el().size(18.0, 18.0)
                    .radius(9.0)
                    .center()
                    .fill(if checked { t.accent } else { t.control_strong })
                    .child(if checked {
                        icon(&CHECK_ICON, 11.0).color(t.on_accent)
                    } else {
                        el()
                    }),
            )
            .child(text(label).font(theme::TAB_LABEL).color(t.text)),
    )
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
