//! LUMON marketplace catalog.
//!
//! Production builds ship no bundled businesses or products: the desktop
//! downloads them from LUMON Core (`businesses.list`, `products.list` and
//! `products.byId`), caches the response on disk, and renders that runtime
//! catalog. The `#[cfg(test)]` constants below are deterministic test fixtures
//! only and are not compiled into the application binary.

#[derive(Clone)]
pub struct Business {
    pub name: String,
    pub city: String,
    pub category: String,
    pub prep_minutes: u32,
    pub rating: f32,
    pub rating_count: u32,
    pub image: &'static [u8],
    pub address: String,
    pub lat: f32,
    pub lng: f32,
    /// Server-computed availability (`isOpen` in `businesses.list`). `None`
    /// when the catalog source did not include availability (legacy cache).
    pub is_open: Option<bool>,
}

impl Business {
    /// Spanish availability label for the current business, or `None` when
    /// the catalog has no availability fact to show.
    pub fn availability_label(&self) -> Option<&'static str> {
        match self.is_open {
            Some(true) => Some("Abierto"),
            Some(false) => Some("Cerrado"),
            None => None,
        }
    }
}

#[derive(Clone)]
pub struct OptionChoice {
    pub name: String,
    pub delta: i64,
}

#[derive(Clone)]
pub struct OptionGroup {
    pub name: String,
    pub required: bool,
    pub multi: bool,
    pub max: usize,
    pub choices: Vec<OptionChoice>,
}

#[derive(Clone)]
pub struct Product {
    pub name: String,
    pub description: String,
    pub price: i64,
    pub business: String,
    pub category: String,
    pub sector: String,
    pub options: Vec<OptionGroup>,
    pub image: &'static [u8],
}

// ---------------------------------------------------------------------------
// Runtime catalog overlay
//
// The bundled snapshot above is the offline/headless fallback. An interactive
// session replaces it with the live LUMON catalog (businesses, products and
// their option groups fetched from the API) and appends the signed-in
// Negocio account's local businesses and products on top so every Cliente
// surface (home, Explorar, storefront, search, product window, cart, checkout
// and orders) sees and can buy them through the same catalog indices.
// ---------------------------------------------------------------------------

use std::cell::RefCell;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct RemoteOptionChoice {
    pub name: String,
    pub delta: i64,
}

#[derive(Clone, Debug)]
pub struct RemoteOptionGroup {
    pub name: String,
    pub required: bool,
    pub multi: bool,
    pub max: usize,
    pub choices: Vec<RemoteOptionChoice>,
}

#[derive(Clone, Debug)]
pub struct RemoteBusinessInput {
    pub id: String,
    pub name: String,
    pub city: String,
    pub category: String,
    pub prep_minutes: u32,
    pub rating: f32,
    pub rating_count: u32,
    pub address: String,
    pub lat: f32,
    pub lng: f32,
    pub image_url: Option<String>,
    /// Server-computed `isOpen` from `businesses.list`.
    pub is_open: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct RemoteProductInput {
    pub id: String,
    pub business_id: String,
    pub name: String,
    pub description: String,
    pub price: i64,
    pub business: String,
    pub category: String,
    pub sector: String,
    pub options: Vec<RemoteOptionGroup>,
    pub image_url: Option<String>,
}

#[derive(Clone)]
pub struct LocalBusinessInput {
    pub name: String,
    pub category: String,
    pub address: String,
    pub prep_minutes: u32,
    pub rating_avg: f32,
    pub rating_count: u32,
    pub lat: f32,
    pub lng: f32,
    pub image_url: Option<String>,
    pub is_open: Option<bool>,
}

#[derive(Clone)]
pub struct LocalProductInput {
    pub name: String,
    pub description: String,
    pub price: i64,
    pub business: String,
    pub category: String,
    pub image_url: Option<String>,
}

#[cfg(test)]
fn fixture_business_name(index: usize) -> String {
    match index {
        0 => "Negocio de prueba 0".to_string(),
        1 => "Negocio de prueba 1".to_string(),
        2 => "Negocio de prueba 2".to_string(),
        3 => "Panadería de prueba".to_string(),
        4 => "Negocio Pollo".to_string(),
        _ => "Negocio de prueba 5".to_string(),
    }
}

/// Deterministic synthetic catalog for unit tests. These are placeholder
/// records, never real LUMON businesses or products, and this module is not
/// compiled into the release binary.
#[cfg(test)]
fn fixture_businesses() -> &'static [Business] {
    static FIXTURE: std::sync::OnceLock<Vec<Business>> = std::sync::OnceLock::new();
    FIXTURE
        .get_or_init(|| {
            (0..6)
                .map(|index| Business {
                    name: fixture_business_name(index),
                    city: "Limón".into(),
                    category: "Categoría de prueba".into(),
                    prep_minutes: 25,
                    rating: 4.0,
                    rating_count: 1,
                    image: &[],
                    address: "Dirección de prueba".into(),
                    lat: 9.99 + index as f32 * 0.001,
                    lng: -83.03 - index as f32 * 0.001,
                    is_open: Some(true),
                })
                .collect()
        })
        .as_slice()
}

#[cfg(test)]
fn fixture_products() -> &'static [Product] {
    static FIXTURE: std::sync::OnceLock<Vec<Product>> = std::sync::OnceLock::new();
    FIXTURE
        .get_or_init(|| {
            (0..68)
                .map(|index| {
                    let name = match index {
                        0 => "Pollo asado de prueba".to_string(),
                        2 => "Nachos de prueba".to_string(),
                        3 => "Tacos de prueba".to_string(),
                        4 => "Batido de piña".to_string(),
                        5 => "Batido de fresa".to_string(),
                        42 => "Producto con opciones".to_string(),
                        _ => format!("Producto de prueba {index}"),
                    };
                    let options: Vec<OptionGroup> = if index == 42 {
                        let choices = vec![
                            OptionChoice {
                                name: "Opción A".into(),
                                delta: 0,
                            },
                            OptionChoice {
                                name: "Opción B".into(),
                                delta: 400,
                            },
                        ];
                        vec![OptionGroup {
                            name: "Grupo requerido".into(),
                            required: true,
                            multi: false,
                            max: 1,
                            choices,
                        }]
                    } else {
                        vec![]
                    };
                    Product {
                        name: name,
                        description: format!("Descripción de prueba {index}"),
                        price: 1000 + index as i64 * 100,
                        business: fixture_business_name(if index == 0 {
                            0
                        } else if index == 1 {
                            1
                        } else if index == 2 {
                            4
                        } else if index == 3 || index == 4 || index == 5 {
                            3
                        } else {
                            index % 6
                        }),
                        category: match index {
                            1 => "Pollo".to_string(),
                            _ => format!("Categoría de prueba {}", index % 8),
                        },
                        sector: format!("Sector de prueba {}", index % 3),
                        options,
                        image: &[],
                    }
                })
                .collect()
        })
        .as_slice()
}

fn fallback_businesses() -> &'static [Business] {
    #[cfg(test)]
    {
        fixture_businesses()
    }
    #[cfg(not(test))]
    {
        &[]
    }
}

fn fallback_products() -> &'static [Product] {
    #[cfg(test)]
    {
        fixture_products()
    }
    #[cfg(not(test))]
    {
        &[]
    }
}

struct RuntimeCatalog {
    businesses: Arc<[Business]>,
    products: Arc<[Product]>,
    business_images: Vec<Option<String>>,
    product_images: Vec<Option<String>>,
    live_businesses: Vec<RemoteBusinessInput>,
    live_products: Vec<RemoteProductInput>,
    local_businesses: Vec<LocalBusinessInput>,
    local_products: Vec<LocalProductInput>,
    base_businesses: usize,
    base_products: usize,
    revision: u64,
}

impl RuntimeCatalog {
    fn new() -> Self {
        Self {
            businesses: fallback_businesses().into(),
            products: fallback_products().into(),
            business_images: Vec::new(),
            product_images: Vec::new(),
            live_businesses: Vec::new(),
            live_products: Vec::new(),
            local_businesses: Vec::new(),
            local_products: Vec::new(),
            base_businesses: fallback_businesses().len(),
            base_products: fallback_products().len(),
            revision: 0,
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<RuntimeCatalog> = RefCell::new(RuntimeCatalog::new());
}

/// Unified businesses: live LUMON catalog when loaded, otherwise the bundled
/// fallback, followed by local merchant businesses.
pub fn businesses() -> Arc<[Business]> {
    RUNTIME.with(|cell| cell.borrow().businesses.clone())
}

/// Unified products: live LUMON catalog when loaded, otherwise the bundled
/// fallback, followed by available local merchant products.
pub fn products() -> Arc<[Product]> {
    RUNTIME.with(|cell| cell.borrow().products.clone())
}

/// Number of businesses before the local merchant overlay.
pub fn business_base() -> usize {
    RUNTIME.with(|cell| cell.borrow().base_businesses)
}

/// Number of products before the local merchant overlay.
pub fn product_base() -> usize {
    RUNTIME.with(|cell| cell.borrow().base_products)
}

/// True once the live LUMON catalog has replaced the bundled fallback.
pub fn live_loaded() -> bool {
    RUNTIME.with(|cell| {
        let catalog = cell.borrow();
        !catalog.live_businesses.is_empty() || !catalog.live_products.is_empty()
    })
}

/// Monotonic catalog revision; indexes rebuild when this changes.
pub fn revision() -> u64 {
    RUNTIME.with(|cell| cell.borrow().revision)
}

/// Remote image URL for a runtime business, when one was loaded from the API.
pub fn business_image_url(idx: usize) -> Option<String> {
    RUNTIME.with(|cell| cell.borrow().business_images.get(idx).cloned().flatten())
}

/// Remote image URL for a runtime product, when one was loaded from the API.
pub fn product_image_url(idx: usize) -> Option<String> {
    RUNTIME.with(|cell| cell.borrow().product_images.get(idx).cloned().flatten())
}

pub fn remote_product(idx: usize) -> Option<(String, String)> {
    RUNTIME.with(|cell| {
        cell.borrow()
            .live_products
            .get(idx)
            .filter(|p| !p.id.is_empty() && !p.business_id.is_empty())
            .map(|p| (p.id.clone(), p.business_id.clone()))
    })
}

pub fn remote_business(idx: usize) -> Option<String> {
    RUNTIME.with(|cell| {
        cell.borrow()
            .live_businesses
            .get(idx)
            .filter(|b| !b.id.is_empty())
            .map(|b| b.id.clone())
    })
}

/// Resolves a stable server product id to its current runtime catalog position.
pub fn product_index_by_id(id: &str) -> Option<usize> {
    if id.is_empty() {
        return None;
    }
    RUNTIME.with(|cell| {
        cell.borrow()
            .live_products
            .iter()
            .position(|product| product.id == id)
    })
}

/// Resolves a stable server business id to its current runtime catalog position.
pub fn business_index_by_id(id: &str) -> Option<usize> {
    if id.is_empty() {
        return None;
    }
    RUNTIME.with(|cell| {
        cell.borrow()
            .live_businesses
            .iter()
            .position(|business| business.id == id)
    })
}

pub fn remote_rows() -> (Vec<RemoteBusinessInput>, Vec<RemoteProductInput>) {
    RUNTIME.with(|cell| {
        let c = cell.borrow();
        (c.live_businesses.clone(), c.live_products.clone())
    })
}

fn build_runtime_catalog(
    live_businesses: &[RemoteBusinessInput],
    live_products: &[RemoteProductInput],
    local_businesses: &[LocalBusinessInput],
    local_products: &[LocalProductInput],
) -> (
    Vec<Business>,
    Vec<Product>,
    Vec<Option<String>>,
    Vec<Option<String>>,
) {
    let live_mode = !live_businesses.is_empty() || !live_products.is_empty();
    let mut all_businesses: Vec<Business> = Vec::new();
    let mut business_images: Vec<Option<String>> = Vec::new();
    if live_mode {
        for b in live_businesses {
            all_businesses.push(Business {
                name: b.name.clone(),
                city: b.city.clone(),
                category: b.category.clone(),
                prep_minutes: b.prep_minutes,
                rating: b.rating,
                rating_count: b.rating_count,
                image: &[],
                address: b.address.clone(),
                lat: b.lat,
                lng: b.lng,
                is_open: b.is_open,
            });
            business_images.push(b.image_url.clone().filter(|u| !u.trim().is_empty()));
        }
    } else {
        for b in fallback_businesses() {
            all_businesses.push(b.clone());
            business_images.push(None);
        }
    }
    for b in local_businesses {
        all_businesses.push(Business {
            name: b.name.clone(),
            city: "Limón".into(),
            category: b.category.clone(),
            prep_minutes: b.prep_minutes,
            rating: b.rating_avg,
            rating_count: b.rating_count,
            image: &[],
            address: b.address.clone(),
            lat: b.lat,
            lng: b.lng,
            is_open: b.is_open,
        });
        business_images.push(b.image_url.clone().filter(|u| !u.trim().is_empty()));
    }

    let mut all_products: Vec<Product> = Vec::new();
    let mut product_images: Vec<Option<String>> = Vec::new();
    if live_mode {
        for p in live_products {
            let groups: Vec<OptionGroup> = p
                .options
                .iter()
                .filter(|g| !g.choices.is_empty())
                .map(|g| {
                    let choices: Vec<OptionChoice> = g
                        .choices
                        .iter()
                        .map(|c| OptionChoice {
                            name: c.name.clone(),
                            delta: c.delta,
                        })
                        .collect();
                    OptionGroup {
                        name: g.name.clone(),
                        required: g.required,
                        multi: g.multi,
                        max: g.max.max(1),
                        choices,
                    }
                })
                .collect();
            let options = groups;
            all_products.push(Product {
                name: p.name.clone(),
                description: p.description.clone(),
                price: p.price,
                business: p.business.clone(),
                category: p.category.clone(),
                sector: p.sector.clone(),
                options,
                image: &[],
            });
            product_images.push(p.image_url.clone().filter(|u| !u.trim().is_empty()));
        }
    } else {
        for p in fallback_products() {
            all_products.push(p.clone());
            product_images.push(None);
        }
    }
    for p in local_products {
        all_products.push(Product {
            name: p.name.clone(),
            description: p.description.clone(),
            price: p.price,
            business: p.business.clone(),
            category: p.category.clone(),
            sector: "Varios y Especialidad".into(),
            options: vec![],
            image: &[],
        });
        product_images.push(p.image_url.clone().filter(|u| !u.trim().is_empty()));
    }
    (
        all_businesses,
        all_products,
        business_images,
        product_images,
    )
}

fn rebuild_runtime() {
    let (live_businesses, live_products, local_businesses, local_products) = RUNTIME.with(|cell| {
        let catalog = cell.borrow();
        (
            catalog.live_businesses.clone(),
            catalog.live_products.clone(),
            catalog.local_businesses.clone(),
            catalog.local_products.clone(),
        )
    });
    let (all_businesses, all_products, business_images, product_images) = build_runtime_catalog(
        &live_businesses,
        &live_products,
        &local_businesses,
        &local_products,
    );
    // build_runtime_catalog appended local entries after the base slice.
    let base_businesses = all_businesses.len() - local_businesses.len();
    let base_products = all_products.len() - local_products.len();
    let businesses = all_businesses.into();
    let products = all_products.into();
    RUNTIME.with(|cell| {
        let mut catalog = cell.borrow_mut();
        catalog.businesses = businesses;
        catalog.products = products;
        catalog.business_images = business_images;
        catalog.product_images = product_images;
        catalog.base_businesses = base_businesses;
        catalog.base_products = base_products;
        catalog.revision += 1;
    });
}

/// Replace the bundled catalog base with the live LUMON marketplace. Local
/// merchant businesses/products stay appended after it.
pub fn set_live(businesses_in: Vec<RemoteBusinessInput>, products_in: Vec<RemoteProductInput>) {
    if businesses_in.is_empty() && products_in.is_empty() {
        return;
    }
    RUNTIME.with(|cell| {
        let mut catalog = cell.borrow_mut();
        catalog.live_businesses = businesses_in;
        catalog.live_products = products_in;
    });
    rebuild_runtime();
}

/// Drop the live catalog and return to the bundled fallback.
pub fn clear_live() {
    RUNTIME.with(|cell| {
        let mut catalog = cell.borrow_mut();
        catalog.live_businesses.clear();
        catalog.live_products.clear();
    });
    rebuild_runtime();
}

/// Replace the local overlay and rebuild the unified catalog.
pub fn set_local(businesses_in: &[LocalBusinessInput], products_in: &[LocalProductInput]) {
    RUNTIME.with(|cell| {
        let mut catalog = cell.borrow_mut();
        catalog.local_businesses = businesses_in.to_vec();
        catalog.local_products = products_in.to_vec();
    });
    rebuild_runtime();
}
