//! Short-lived on-disk cache for the live LUMON marketplace catalog and its
//! media. The cache is populated from the API and reused across launches so
//! the desktop does not re-download every business, product and photo each
//! time it opens. Expired entries are refreshed from LUMON Core.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::catalog::{
    RemoteBusinessInput, RemoteOptionChoice, RemoteOptionGroup, RemoteProductInput,
};

const CACHE_VERSION: u64 = 2;
/// A cached catalog is reused for this long before another API refresh.
pub const CATALOG_TTL_MS: u64 = 12 * 60 * 60 * 1000;
const MAX_CATALOG_BYTES: u64 = 8 * 1024 * 1024;
const MAX_MEDIA_BYTES: usize = 2 * 1024 * 1024;

pub struct CachedCatalog {
    pub saved_at: u64,
    pub businesses: Vec<RemoteBusinessInput>,
    pub products: Vec<RemoteProductInput>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
thread_local! {
    static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn root_dir() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(dir) = TEST_DIR.with(|cell| cell.borrow().clone()) {
        return Some(dir);
    }
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA").filter(|value| !value.is_empty()) {
        return Some(
            PathBuf::from(appdata)
                .join("lumon-desktop")
                .join("catalog-cache"),
        );
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(xdg).join("lumon-desktop").join("catalog-cache"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|value| !value.is_empty()) {
        return Some(
            PathBuf::from(home)
                .join(".cache")
                .join("lumon-desktop")
                .join("catalog-cache"),
        );
    }
    None
}

fn catalog_path() -> Option<PathBuf> {
    root_dir().map(|dir| dir.join("catalog.json"))
}

fn fnv1a(url: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn media_path(url: &str) -> Option<PathBuf> {
    root_dir().map(|dir| dir.join("media").join(format!("{:016x}.img", fnv1a(url))))
}

pub fn is_fresh(saved_at: u64) -> bool {
    let now = now_ms();
    now >= saved_at && now - saved_at <= CATALOG_TTL_MS
}

fn business_json(business: &RemoteBusinessInput) -> Value {
    json!({
        "id": business.id,
        "name": business.name,
        "city": business.city,
        "category": business.category,
        "prepMinutes": business.prep_minutes,
        "rating": business.rating,
        "ratingCount": business.rating_count,
        "address": business.address,
        "lat": business.lat,
        "lng": business.lng,
        "imageUrl": business.image_url,
        "isOpen": business.is_open,
    })
}

fn product_json(product: &RemoteProductInput) -> Value {
    let options: Vec<Value> = product
        .options
        .iter()
        .map(|group| {
            json!({
                "name": group.name,
                "required": group.required,
                "multi": group.multi,
                "max": group.max,
                "choices": group.choices.iter().map(|choice| json!({
                    "name": choice.name,
                    "delta": choice.delta,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "id": product.id,
        "businessId": product.business_id,
        "name": product.name,
        "description": product.description,
        "price": product.price,
        "business": product.business,
        "category": product.category,
        "sector": product.sector,
        "imageUrl": product.image_url,
        "options": options,
    })
}

fn text(row: &Value, key: &str) -> String {
    row.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn optional_text(row: &Value, key: &str) -> Option<String> {
    row.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn business_from_json(row: &Value) -> Option<RemoteBusinessInput> {
    let name = optional_text(row, "name")?;
    Some(RemoteBusinessInput {
        id: text(row,"id"),
        name,
        city: text(row, "city"),
        category: text(row, "category"),
        prep_minutes: row.get("prepMinutes").and_then(Value::as_u64).unwrap_or(25) as u32,
        rating: row.get("rating").and_then(Value::as_f64).unwrap_or(0.0) as f32,
        rating_count: row
            .get("ratingCount")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
        address: text(row, "address"),
        lat: row.get("lat").and_then(Value::as_f64).unwrap_or(0.0) as f32,
        lng: row.get("lng").and_then(Value::as_f64).unwrap_or(0.0) as f32,
        image_url: optional_text(row, "imageUrl"),
        is_open: row.get("isOpen").and_then(Value::as_bool),
    })
}

fn product_from_json(row: &Value) -> Option<RemoteProductInput> {
    let name = optional_text(row, "name")?;
    let business = optional_text(row, "business")?;
    let mut options = Vec::new();
    if let Some(groups) = row.get("options").and_then(Value::as_array) {
        for group in groups {
            let Some(group_name) = optional_text(group, "name") else {
                continue;
            };
            let mut choices = Vec::new();
            if let Some(rows) = group.get("choices").and_then(Value::as_array) {
                for choice in rows {
                    let Some(choice_name) = optional_text(choice, "name") else {
                        continue;
                    };
                    choices.push(RemoteOptionChoice {
                        name: choice_name,
                        delta: choice.get("delta").and_then(Value::as_i64).unwrap_or(0),
                    });
                }
            }
            if choices.is_empty() {
                continue;
            }
            options.push(RemoteOptionGroup {
                name: group_name,
                required: group.get("required").and_then(Value::as_bool).unwrap_or(false),
                multi: group.get("multi").and_then(Value::as_bool).unwrap_or(false),
                max: group.get("max").and_then(Value::as_u64).unwrap_or(1).max(1) as usize,
                choices,
            });
        }
    }
    Some(RemoteProductInput {
        id: text(row,"id"),
        business_id: text(row,"businessId"),
        name,
        description: text(row, "description"),
        price: row.get("price").and_then(Value::as_i64).unwrap_or(0),
        business,
        category: text(row, "category"),
        sector: text(row, "sector"),
        options,
        image_url: optional_text(row, "imageUrl"),
    })
}

/// Read the cached catalog for `base`, if present, valid and not corrupt.
pub fn read(base: &str) -> Option<CachedCatalog> {
    let path = catalog_path()?;
    let metadata = fs::metadata(&path).ok()?;
    if metadata.len() == 0 || metadata.len() > MAX_CATALOG_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    if value.get("version").and_then(Value::as_u64) != Some(CACHE_VERSION) {
        return None;
    }
    if value.get("base").and_then(Value::as_str) != Some(base) {
        return None;
    }
    let saved_at = value.get("savedAt").and_then(Value::as_u64)?;
    let businesses: Vec<RemoteBusinessInput> = value
        .get("businesses")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(business_from_json)
        .collect();
    let products: Vec<RemoteProductInput> = value
        .get("products")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(product_from_json)
        .collect();
    if businesses.is_empty() && products.is_empty() {
        return None;
    }
    Some(CachedCatalog {
        saved_at,
        businesses,
        products,
    })
}

/// Persist the live catalog for the next launch. Best-effort and bounded.
pub fn write(base: &str, businesses: &[RemoteBusinessInput], products: &[RemoteProductInput]) -> bool {
    let Some(path) = catalog_path() else {
        return false;
    };
    let body = json!({
        "version": CACHE_VERSION,
        "base": base,
        "savedAt": now_ms(),
        "businesses": businesses.iter().map(business_json).collect::<Vec<_>>(),
        "products": products.iter().map(product_json).collect::<Vec<_>>(),
    });
    let Ok(bytes) = serde_json::to_vec(&body) else {
        return false;
    };
    if bytes.is_empty() || bytes.len() as u64 > MAX_CATALOG_BYTES {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
    if fs::write(&tmp, &bytes).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    true
}

pub fn read_image(url: &str) -> Option<Vec<u8>> {
    if url.trim().is_empty() {
        return None;
    }
    let path = media_path(url)?;
    let metadata = fs::metadata(&path).ok()?;
    if metadata.len() == 0 || metadata.len() > MAX_MEDIA_BYTES as u64 {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    (!bytes.is_empty() && bytes.len() <= MAX_MEDIA_BYTES).then_some(bytes)
}

pub fn write_image(url: &str, bytes: &[u8]) -> bool {
    if url.trim().is_empty() || bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
        return false;
    }
    let Some(path) = media_path(url) else {
        return false;
    };
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let tmp = path.with_extension(format!("img.tmp-{}", std::process::id()));
    if fs::write(&tmp, bytes).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_cache_round_trips_businesses_products_and_options() {
        let businesses = vec![RemoteBusinessInput {
            id: String::new(),
            name: "Demo".to_string(),
            city: "Limón".to_string(),
            category: "Restaurantes".to_string(),
            prep_minutes: 25,
            rating: 4.5,
            rating_count: 7,
            address: "Calle 3".to_string(),
            lat: 9.99,
            lng: -83.03,
            image_url: Some("https://example.test/cover.webp".to_string()),
            is_open: Some(true),
        }];
        let products = vec![RemoteProductInput {
            id: String::new(),
            business_id:String::new(),
            name: "demo".to_string(),
            description: "desc".to_string(),
            price: 750,
            business: "Demo".to_string(),
            category: "Platos fuertes".to_string(),
            sector: "Platos fuertes".to_string(),
            options: vec![RemoteOptionGroup {
                name: "Toppings".to_string(),
                required: true,
                multi: true,
                max: 3,
                choices: vec![RemoteOptionChoice {
                    name: "Chocolate".to_string(),
                    delta: 50,
                }],
            }],
            image_url: None,
        }];
        let body = json!({
            "version": CACHE_VERSION,
            "base": "https://api.example.test",
            "savedAt": 1234,
            "businesses": businesses.iter().map(business_json).collect::<Vec<_>>(),
            "products": products.iter().map(product_json).collect::<Vec<_>>(),
        });
        let bytes = serde_json::to_vec(&body).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        let read_businesses: Vec<RemoteBusinessInput> = value["businesses"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(business_from_json)
            .collect();
        let read_products: Vec<RemoteProductInput> = value["products"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(product_from_json)
            .collect();
        assert_eq!(read_businesses.len(), 1);
        assert_eq!(read_businesses[0].name, "Demo");
        assert_eq!(read_businesses[0].prep_minutes, 25);
        assert_eq!(read_businesses[0].image_url.as_deref(), Some("https://example.test/cover.webp"));
        assert_eq!(read_businesses[0].is_open, Some(true));
        assert_eq!(read_products.len(), 1);
        assert_eq!(read_products[0].name, "demo");
        assert_eq!(read_products[0].price, 750);
        assert_eq!(read_products[0].options.len(), 1);
        assert!(read_products[0].options[0].required);
        assert_eq!(read_products[0].options[0].choices[0].delta, 50);
        assert!(is_fresh(now_ms()));
        assert!(!is_fresh(0));
    }

    #[test]
    fn legacy_cached_business_without_is_open_reads_as_unknown_availability() {
        let row = json!({
            "name": "Legacy",
            "city": "Limón",
            "category": "Comida",
            "prepMinutes": 30,
            "rating": 4.5,
            "ratingCount": 3,
            "address": "Limón",
            "lat": 9.99,
            "lng": -83.03,
        });
        let business = business_from_json(&row).expect("legacy business parses");
        assert_eq!(business.is_open, None);
    }

    #[test]
    fn catalog_cache_round_trips_on_disk_and_isolates_base_and_media() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-catalog-cache");
        let _ = fs::remove_dir_all(&dir);
        TEST_DIR.with(|cell| *cell.borrow_mut() = Some(dir.clone()));
        let base = "https://api.example.test";
        let businesses = vec![RemoteBusinessInput {
            id: String::new(),
            name: "Demo".to_string(),
            city: "Limón".to_string(),
            category: "Restaurantes".to_string(),
            prep_minutes: 25,
            rating: 4.0,
            rating_count: 2,
            address: "Calle 3".to_string(),
            lat: 9.99,
            lng: -83.03,
            image_url: Some("https://api.example.test/files/cover".to_string()),
            is_open: Some(false),
        }];
        let products = vec![RemoteProductInput {
            id: String::new(),
            business_id:String::new(),
            name: "Pan largo".to_string(),
            description: String::new(),
            price: 750,
            business: "Demo".to_string(),
            category: "Platos fuertes".to_string(),
            sector: "Platos fuertes".to_string(),
            options: Vec::new(),
            image_url: None,
        }];
        assert!(write(base, &businesses, &products));
        let cached = read(base).expect("cached catalog");
        assert!(is_fresh(cached.saved_at));
        assert_eq!(cached.businesses.len(), 1);
        assert_eq!(cached.businesses[0].name, "Demo");
        assert_eq!(cached.businesses[0].is_open, Some(false));
        assert_eq!(cached.products.len(), 1);
        assert_eq!(cached.products[0].price, 750);
        assert!(read("https://other.example.test").is_none());
        let url = "https://api.example.test/files/cover";
        assert!(read_image(url).is_none());
        assert!(write_image(url, b"image-bytes"));
        assert_eq!(read_image(url).as_deref(), Some(&b"image-bytes"[..]));
        let _ = fs::remove_dir_all(&dir);
        TEST_DIR.with(|cell| *cell.borrow_mut() = None);
    }
}
