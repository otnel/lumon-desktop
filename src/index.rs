//! Shared catalog index — precomputed lookups over the bundled catalog snapshot.
//!
//! Built once on first use with [`OnceLock`] and shared by every marketplace
//! surface (Inicio, Explorar, storefront, command palette). Reads are
//! deterministic and cheap: categories sorted by size, one-based category
//! product lists, per-business product lists, accent-folded search ranking and
//! per-zone distance ordering.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::catalog;
use crate::location::{ZONES, distance_km};

/// Lowercases and strips Spanish diacritics (`áéíóúüñ`, plus other Latin-1
/// accents) so typed queries match accented catalog names:
/// `panaderia` → `panadería`, `pina` → `piña`, `frappe` → `frappé`.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(fold_char)
        .collect()
}

fn fold_char(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'å' => 'a',
        'ø' => 'o',
        'ð' => 'd',
        'ý' | 'ÿ' => 'y',
        'þ' => 't',
        'ß' => 's',
        _ => c,
    }
}

/// One catalog category derived from products, ordered by product count
/// (descending) then name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CategoryInfo {
    pub name: &'static str,
    pub count: usize,
    /// Catalog index of the first product in this category.
    pub first_idx: usize,
    /// Root sector of the first product in this category.
    pub sector: &'static str,
}

struct CategoryIndex {
    infos: Vec<CategoryInfo>,
    products: Vec<Vec<usize>>,
}

static CATEGORY_INDEX: OnceLock<CategoryIndex> = OnceLock::new();

fn category_index() -> &'static CategoryIndex {
    CATEGORY_INDEX.get_or_init(|| {
        // One pass in catalog order: each bucket keeps ascending product
        // indices, and `first_idx` / `sector` come from the first product seen
        // for that category.
        let mut names: Vec<(&'static str, &'static str)> = Vec::new();
        let mut buckets: Vec<Vec<usize>> = Vec::new();
        let mut lookup: HashMap<&'static str, usize> = HashMap::new();
        for (idx, product) in catalog::PRODUCTS.iter().enumerate() {
            let name = product.category;
            if name.trim().is_empty() {
                continue;
            }
            let slot = match lookup.get(name) {
                Some(&slot) => slot,
                None => {
                    let slot = buckets.len();
                    lookup.insert(name, slot);
                    names.push((name, product.sector));
                    buckets.push(Vec::new());
                    slot
                }
            };
            buckets[slot].push(idx);
        }

        let mut order: Vec<usize> = (0..buckets.len()).collect();
        order.sort_by(|&a, &b| {
            buckets[b]
                .len()
                .cmp(&buckets[a].len())
                .then_with(|| names[a].0.cmp(names[b].0))
        });

        let mut infos = Vec::with_capacity(order.len());
        let mut products = Vec::with_capacity(order.len());
        for pos in order {
            let indices = std::mem::take(&mut buckets[pos]);
            infos.push(CategoryInfo {
                name: names[pos].0,
                count: indices.len(),
                first_idx: indices[0],
                sector: names[pos].1,
            });
            products.push(indices);
        }
        CategoryIndex { infos, products }
    })
}

/// Categories with at least one product, ordered by product count (descending)
/// then name.
pub fn categories() -> &'static [CategoryInfo] {
    category_index().infos.as_slice()
}

/// Product indices for a one-based category position in [`categories`] order.
/// `0` and out-of-range positions return an empty slice.
pub fn category_products(one_based: usize) -> &'static [usize] {
    match one_based
        .checked_sub(1)
        .and_then(|pos| category_index().products.get(pos))
    {
        Some(products) => products.as_slice(),
        None => &[],
    }
}

static BUSINESS_PRODUCTS: OnceLock<Vec<Vec<usize>>> = OnceLock::new();

fn business_product_index() -> &'static [Vec<usize>] {
    BUSINESS_PRODUCTS
        .get_or_init(|| {
            let mut lookup: HashMap<&'static str, usize> =
                HashMap::with_capacity(catalog::BUSINESSES.len());
            for (idx, business) in catalog::BUSINESSES.iter().enumerate() {
                lookup.entry(business.name).or_insert(idx);
            }
            let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); catalog::BUSINESSES.len()];
            for (idx, product) in catalog::PRODUCTS.iter().enumerate() {
                if let Some(&biz_idx) = lookup.get(product.business) {
                    buckets[biz_idx].push(idx);
                }
            }
            buckets
        })
        .as_slice()
}

/// Product indices sold by the business at `biz_idx` (catalog order). Unknown
/// business indices return an empty slice.
pub fn business_products(biz_idx: usize) -> &'static [usize] {
    match business_product_index().get(biz_idx) {
        Some(products) => products.as_slice(),
        None => &[],
    }
}

struct ProductKey {
    name: String,
    name_words: Vec<String>,
    category: String,
    business: String,
    sector: String,
}

static SEARCH_INDEX: OnceLock<Vec<ProductKey>> = OnceLock::new();

fn search_index() -> &'static [ProductKey] {
    SEARCH_INDEX
        .get_or_init(|| {
            catalog::PRODUCTS
                .iter()
                .map(|product| {
                    let name = fold(product.name);
                    let name_words = name
                        .split(|c: char| !c.is_alphanumeric())
                        .filter(|word| !word.is_empty())
                        .map(str::to_owned)
                        .collect();
                    ProductKey {
                        name,
                        name_words,
                        category: fold(product.category),
                        business: fold(product.business),
                        sector: fold(product.sector),
                    }
                })
                .collect()
        })
        .as_slice()
}

/// Lower ranks sort first: exact name, name prefix, name word-prefix, name
/// substring, then category, business and sector substring.
fn search_rank(key: &ProductKey, query: &str) -> Option<u8> {
    if key.name == query {
        return Some(0);
    }
    if key.name.starts_with(query) {
        return Some(1);
    }
    if key.name_words.iter().any(|word| word.starts_with(query)) {
        return Some(2);
    }
    if key.name.contains(query) {
        return Some(3);
    }
    if key.category.contains(query) {
        return Some(4);
    }
    if key.business.contains(query) {
        return Some(5);
    }
    if key.sector.contains(query) {
        return Some(6);
    }
    // Multi-token fallback: every token must match the same field.
    let tokens: Vec<&str> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.len() > 1 {
        if field_has_all(&key.name, &tokens) {
            return Some(3);
        }
        if field_has_all(&key.category, &tokens) {
            return Some(4);
        }
        if field_has_all(&key.business, &tokens) {
            return Some(5);
        }
        if field_has_all(&key.sector, &tokens) {
            return Some(6);
        }
    }
    None
}

fn field_has_all(field: &str, tokens: &[&str]) -> bool {
    tokens.iter().all(|token| {
        field.contains(*token)
            || field
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| !word.is_empty() && word.starts_with(*token))
    })
}

/// Accent-insensitive product search. Returns matching catalog indices ranked
/// exact name → name word-prefix → name contains → category → business →
/// sector, ties broken by original catalog index. Empty or blank queries
/// return no results.
pub fn search_products(query: &str) -> Vec<usize> {
    let folded = fold(query.trim());
    if folded.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u8, usize)> = search_index()
        .iter()
        .enumerate()
        .filter_map(|(idx, key)| search_rank(key, &folded).map(|rank| (rank, idx)))
        .collect();
    hits.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, idx)| idx).collect()
}

fn clamped_zone(zone: usize) -> usize {
    zone.min(ZONES.len().saturating_sub(1))
}

/// Distance in kilometres (haversine) from the selected zone to a business.
/// Unknown zones clamp to the last configured zone; unknown businesses return
/// infinity so they sort last.
pub fn business_distance(zone: usize, biz_idx: usize) -> f32 {
    let Some(origin) = ZONES.get(clamped_zone(zone)) else {
        return f32::INFINITY;
    };
    let Some(business) = catalog::BUSINESSES.get(biz_idx) else {
        return f32::INFINITY;
    };
    distance_km(origin.lat, origin.lng, business.lat, business.lng)
}

static PRODUCT_BUSINESS: OnceLock<Vec<Option<usize>>> = OnceLock::new();

fn product_business_index() -> &'static [Option<usize>] {
    PRODUCT_BUSINESS
        .get_or_init(|| {
            let mut lookup: HashMap<&'static str, usize> =
                HashMap::with_capacity(catalog::BUSINESSES.len());
            for (idx, business) in catalog::BUSINESSES.iter().enumerate() {
                lookup.entry(business.name).or_insert(idx);
            }
            catalog::PRODUCTS
                .iter()
                .map(|product| lookup.get(product.business).copied())
                .collect()
        })
        .as_slice()
}

/// Distance in kilometres from the selected zone to the business that sells a
/// product. Unknown products or businesses return infinity.
pub fn product_distance(zone: usize, product_idx: usize) -> f32 {
    match product_business_index().get(product_idx).copied().flatten() {
        Some(biz_idx) => business_distance(zone, biz_idx),
        None => f32::INFINITY,
    }
}

static DISTANCE_ORDER: OnceLock<Vec<OnceLock<Vec<usize>>>> = OnceLock::new();

/// All product indices ordered for the selected zone: by business distance
/// from the zone, then original catalog index. Cached per zone.
pub fn sorted_products_by_distance(zone: usize) -> &'static [usize] {
    let zone_count = ZONES.len().max(1);
    let zone = clamped_zone(zone);
    let cache = DISTANCE_ORDER.get_or_init(|| (0..zone_count).map(|_| OnceLock::new()).collect());
    let Some(slot) = cache.get(zone) else {
        return &[];
    };
    slot.get_or_init(|| {
        let business_distances: Vec<f32> = (0..catalog::BUSINESSES.len())
            .map(|biz_idx| business_distance(zone, biz_idx))
            .collect();
        let product_business = product_business_index();
        let distance_of = |product_idx: usize| {
            product_business
                .get(product_idx)
                .copied()
                .flatten()
                .and_then(|biz_idx| business_distances.get(biz_idx).copied())
                .unwrap_or(f32::INFINITY)
        };
        let mut order: Vec<usize> = (0..catalog::PRODUCTS.len()).collect();
        order.sort_by(|&a, &b| {
            distance_of(a)
                .total_cmp(&distance_of(b))
                .then_with(|| a.cmp(&b))
        });
        order
    })
    .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_lowercases_and_strips_spanish_accents() {
        assert_eq!(fold("Panadería y cafetería BM"), "panaderia y cafeteria bm");
        assert_eq!(fold("Piña"), "pina");
        assert_eq!(fold("Frappé de chocolate"), "frappe de chocolate");
        assert_eq!(fold("Pingüino ÚNICO"), "pinguino unico");
        assert_eq!(
            fold("Smothies de sandía con limón"),
            "smothies de sandia con limon"
        );
        assert_eq!(fold(""), "");
    }

    #[test]
    fn categories_cover_every_product_sorted_by_count_then_name() {
        let listed = categories();
        assert!(!listed.is_empty());
        let total: usize = listed.iter().map(|category| category.count).sum();
        assert_eq!(total, catalog::PRODUCTS.len());

        for (pos, category) in listed.iter().enumerate() {
            assert!(category.count > 0, "{} must have products", category.name);
            let products = category_products(pos + 1);
            assert_eq!(products.len(), category.count);
            assert_eq!(products.first().copied(), Some(category.first_idx));
            let first = &catalog::PRODUCTS[category.first_idx];
            assert_eq!(first.category, category.name);
            assert_eq!(first.sector, category.sector);
            for &idx in products {
                assert_eq!(catalog::PRODUCTS[idx].category, category.name);
            }
            if pos > 0 {
                let previous = &listed[pos - 1];
                assert!(
                    previous.count > category.count
                        || (previous.count == category.count && previous.name <= category.name),
                    "categories must be ordered by count desc then name"
                );
            }
        }

        assert!(category_products(0).is_empty());
        assert!(category_products(listed.len() + 1).is_empty());
    }

    #[test]
    fn business_products_lists_every_product_for_its_business() {
        for (biz_idx, business) in catalog::BUSINESSES.iter().enumerate() {
            let listed = business_products(biz_idx);
            let expected: Vec<usize> = catalog::PRODUCTS
                .iter()
                .enumerate()
                .filter(|(_, product)| product.business == business.name)
                .map(|(idx, _)| idx)
                .collect();
            assert_eq!(listed, expected.as_slice());
            assert!(!listed.is_empty(), "{} must have products", business.name);
        }
        assert!(business_products(catalog::BUSINESSES.len()).is_empty());
    }

    #[test]
    fn search_is_accent_insensitive_and_finds_nachos() {
        let nachos = search_products("Nachos");
        let nachos_idx = catalog::PRODUCTS
            .iter()
            .position(|product| product.name == "Nachos")
            .expect("catalog includes Nachos");
        assert_eq!(nachos.first().copied(), Some(nachos_idx));

        let mut seen = vec![false; catalog::PRODUCTS.len()];
        for &idx in &nachos {
            assert!(idx < seen.len());
            assert!(!seen[idx], "search results must not repeat products");
            seen[idx] = true;
        }

        assert!(search_products("").is_empty());
        assert!(search_products("   ").is_empty());
        assert!(search_products("zzz-sin-resultado").is_empty());

        let panaderia = search_products("panaderia");
        assert!(!panaderia.is_empty());
        assert_eq!(panaderia, search_products("PANADERÍA"));
        assert!(
            panaderia
                .iter()
                .any(|&idx| catalog::PRODUCTS[idx].business == "Panadería y cafetería BM")
        );

        let pina = search_products("pina");
        assert!(!pina.is_empty());
        assert!(
            pina.iter()
                .any(|&idx| catalog::PRODUCTS[idx].name.contains("piña"))
        );

        let fresa = search_products("fresa");
        assert!(!fresa.is_empty());
        assert!(
            fresa
                .iter()
                .any(|&idx| fold(catalog::PRODUCTS[idx].name).contains("fresa"))
        );
    }

    #[test]
    fn search_ranks_names_before_category_and_business() {
        let tacos = search_products("tacos");
        assert_eq!(catalog::PRODUCTS[tacos[0]].name, "Tacos");

        let hits = search_products("pollo");
        assert!(!hits.is_empty());
        let pos_of = |predicate: fn(&catalog::Product) -> bool| {
            hits.iter()
                .position(|&idx| predicate(&catalog::PRODUCTS[idx]))
                .expect("expected match in search results")
        };

        let name_hit = pos_of(|product| product.name == "10 piezas de pollo");
        let category_only = pos_of(|product| {
            !fold(product.name).contains("pollo")
                && fold(product.category).contains("pollo")
                && !fold(product.business).contains("pollo")
        });
        let business_only = pos_of(|product| {
            !fold(product.name).contains("pollo")
                && !fold(product.category).contains("pollo")
                && fold(product.business).contains("pollo")
        });
        assert!(name_hit < category_only);
        assert!(category_only < business_only);
    }

    #[test]
    fn distances_use_zone_haversine_and_clamp_zone() {
        let zone = &ZONES[0];
        let business = &catalog::BUSINESSES[0];
        let expected = distance_km(zone.lat, zone.lng, business.lat, business.lng);
        assert!((business_distance(0, 0) - expected).abs() < 1e-4);

        let last = ZONES.len().saturating_sub(1);
        assert_eq!(business_distance(usize::MAX, 0), business_distance(last, 0));
        assert!(business_distance(0, catalog::BUSINESSES.len()).is_infinite());

        let nachos_idx = catalog::PRODUCTS
            .iter()
            .position(|product| product.name == "Nachos")
            .unwrap();
        let nachos_business = catalog::BUSINESSES
            .iter()
            .position(|biz| biz.name == catalog::PRODUCTS[nachos_idx].business)
            .unwrap();
        assert_eq!(
            product_distance(0, nachos_idx),
            business_distance(0, nachos_business)
        );
        assert!(product_distance(0, catalog::PRODUCTS.len()).is_infinite());

        // Products from the same business share one distance for every zone.
        let same_business = catalog::PRODUCTS
            .iter()
            .enumerate()
            .filter(|(_, product)| product.business == catalog::PRODUCTS[nachos_idx].business)
            .map(|(idx, _)| idx);
        let last_zone = ZONES.len().saturating_sub(1);
        for idx in same_business {
            assert_eq!(
                product_distance(last_zone, idx),
                product_distance(last_zone, nachos_idx)
            );
        }
    }

    #[test]
    fn sorted_products_by_distance_orders_by_distance_then_index() {
        for zone in 0..ZONES.len() {
            let sorted = sorted_products_by_distance(zone);
            assert_eq!(sorted.len(), catalog::PRODUCTS.len());

            let mut seen = vec![false; catalog::PRODUCTS.len()];
            for &idx in sorted {
                assert!(idx < seen.len());
                assert!(!seen[idx]);
                seen[idx] = true;
            }

            for pair in sorted.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (da, db) = (product_distance(zone, a), product_distance(zone, b));
                assert!(da <= db, "distance order violated in zone {zone}");
                if da == db {
                    assert!(a < b, "equal distances must keep catalog order");
                }
            }

            let nearest = (0..catalog::BUSINESSES.len())
                .min_by(|&a, &b| business_distance(zone, a).total_cmp(&business_distance(zone, b)))
                .unwrap();
            assert_eq!(
                catalog::PRODUCTS[sorted[0]].business,
                catalog::BUSINESSES[nearest].name
            );

            assert_eq!(
                sorted.as_ptr(),
                sorted_products_by_distance(zone).as_ptr(),
                "zone order must be cached"
            );
        }

        let last = ZONES.len().saturating_sub(1);
        assert_eq!(
            sorted_products_by_distance(usize::MAX).as_ptr(),
            sorted_products_by_distance(last).as_ptr()
        );
    }
}
