//! Shared catalog index — precomputed lookups over the bundled catalog snapshot.
//!
//! Built once on first use with [`OnceLock`] and shared by every marketplace
//! surface (Inicio, Explorar, storefront, command palette). Reads are
//! deterministic and cheap: categories sorted by size, one-based category
//! product lists, per-business product lists, accent-folded search ranking and
//! per-zone distance ordering.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::catalog;
use crate::location::distance_km;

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryInfo {
    pub name: String,
    pub count: usize,
    /// Catalog index of the first product in this category.
    pub first_idx: usize,
    /// Root sector of the first product in this category.
    pub sector: String,
}

struct CatalogIndex {
    revision: u64,
    infos: Arc<[CategoryInfo]>,
    category_products: Vec<Arc<[usize]>>,
    business_products: Vec<Arc<[usize]>>,
    search: Arc<[ProductKey]>,
    product_business: Arc<[Option<usize>]>,
}

thread_local! { static INDEX: RefCell<Option<CatalogIndex>> = const { RefCell::new(None) }; }

fn build_index() -> CatalogIndex {
    let products = catalog::products();
    let businesses = catalog::businesses();

    // Categories in catalog order.
    let mut names: Vec<(&str, &str)> = Vec::new();
    let mut buckets: Vec<Vec<usize>> = Vec::new();
    let mut category_lookup: HashMap<&str, usize> = HashMap::new();
    for (idx, product) in products.iter().enumerate() {
        let name = product.category.as_str();
        if name.trim().is_empty() {
            continue;
        }
        let slot = match category_lookup.get(name) {
            Some(&slot) => slot,
            None => {
                let slot = buckets.len();
                category_lookup.insert(name, slot);
                names.push((name, &product.sector));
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
    let mut category_products = Vec::with_capacity(order.len());
    for pos in order {
        let indices = std::mem::take(&mut buckets[pos]);
        infos.push(CategoryInfo {
            name: names[pos].0.to_owned(),
            count: indices.len(),
            first_idx: indices[0],
            sector: names[pos].1.to_owned(),
        });
        category_products.push(indices);
    }

    // Per-business product lists.
    let mut business_lookup: HashMap<&str, usize> = HashMap::with_capacity(businesses.len());
    for (idx, business) in businesses.iter().enumerate() {
        business_lookup.entry(&business.name).or_insert(idx);
    }
    let business_ids: HashMap<_, _> = (0..businesses.len())
        .filter_map(|i| catalog::remote_business(i).map(|id| (id, i)))
        .collect();
    let mut business_products: Vec<Vec<usize>> = vec![Vec::new(); businesses.len()];
    let mut product_business: Vec<Option<usize>> = Vec::with_capacity(products.len());
    for (idx, product) in products.iter().enumerate() {
        let biz_idx = if let Some((_, id)) = catalog::remote_product(idx) {
            business_ids.get(&id).copied()
        } else {
            business_lookup.get(product.business.as_str()).copied()
        };
        product_business.push(biz_idx);
        if let Some(biz_idx) = biz_idx {
            business_products[biz_idx].push(idx);
        }
    }

    // Accent-folded search keys.
    let search: Vec<ProductKey> = products
        .iter()
        .map(|product| {
            let name = fold(&product.name);
            let name_words = name
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect();
            ProductKey {
                name,
                name_words,
                category: fold(&product.category),
                business: fold(&product.business),
                sector: fold(&product.sector),
            }
        })
        .collect();

    CatalogIndex {
        revision: catalog::revision(),
        infos: infos.into(),
        category_products: category_products.into_iter().map(Arc::from).collect(),
        business_products: business_products.into_iter().map(Arc::from).collect(),
        search: search.into(),
        product_business: product_business.into(),
    }
}

fn with_index<R>(read: impl FnOnce(&CatalogIndex) -> R) -> R {
    INDEX.with(|slot| {
        if slot
            .borrow()
            .as_ref()
            .is_none_or(|i| i.revision != catalog::revision())
        {
            slot.replace(Some(build_index()));
        }
        read(slot.borrow().as_ref().expect("index initialized"))
    })
}

/// Categories with at least one product, ordered by product count (descending)
/// then name.
pub fn categories() -> Arc<[CategoryInfo]> {
    with_index(|index| index.infos.clone())
}

/// Product indices for a one-based category position in [`categories`] order.
/// `0` and out-of-range positions return an empty slice.
pub fn category_products(one_based: usize) -> Arc<[usize]> {
    with_index(|index| {
        one_based
            .checked_sub(1)
            .and_then(|pos| index.category_products.get(pos))
            .cloned()
            .unwrap_or_default()
    })
}

/// Product indices sold by the business at `biz_idx` (catalog order). Unknown
/// business indices return an empty slice.
pub fn business_products(biz_idx: usize) -> Arc<[usize]> {
    with_index(|index| {
        index
            .business_products
            .get(biz_idx)
            .cloned()
            .unwrap_or_default()
    })
}

struct ProductKey {
    name: String,
    name_words: Vec<String>,
    category: String,
    business: String,
    sector: String,
}

/// Lower ranks sort first: exact name, name prefix, name word-prefix, name
/// substring, then category, business and sector substring.
fn search_rank(key: &ProductKey, query: &str, tokens: &[&str]) -> Option<u8> {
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
    if tokens.len() > 1 {
        if field_has_all(&key.name, tokens) {
            return Some(3);
        }
        if field_has_all(&key.category, tokens) {
            return Some(4);
        }
        if field_has_all(&key.business, tokens) {
            return Some(5);
        }
        if field_has_all(&key.sector, tokens) {
            return Some(6);
        }
    }
    None
}

fn field_has_all(field: &str, tokens: &[&str]) -> bool {
    tokens.iter().all(|token| field.contains(*token))
}

/// Accent-insensitive product search. Returns matching catalog indices ranked
/// exact name → name word-prefix → name contains → category → business →
/// sector, ties broken by original catalog index. Empty or blank queries
/// return no results.
pub fn search_products(query: &str) -> Vec<usize> {
    search_products_near(query, None)
}

/// Use the same indexed ranks on both discovery screens. With a location,
/// distance breaks ties within a rank, never ahead of a better name match.
pub(crate) fn search_products_near(query: &str, origin: Option<(f32, f32)>) -> Vec<usize> {
    let folded = fold(query.trim());
    if folded.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<_> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    // Take the immutable slices together, then release the index lock before
    // searching. Compute each matching business's distance at most once.
    let (keys, owners) = with_index(|index| (index.search.clone(), index.product_business.clone()));
    let mut distances = HashMap::new();
    let mut hits: Vec<_> = keys
        .iter()
        .enumerate()
        .filter_map(|(idx, key)| {
            let rank = search_rank(key, &folded, &tokens)?;
            let km = match (origin, owners[idx]) {
                (Some(_), Some(biz)) => *distances
                    .entry(biz)
                    .or_insert_with(|| business_distance(origin, biz)),
                _ => f32::INFINITY,
            };
            Some((rank, km, idx))
        })
        .collect();
    hits.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    hits.into_iter().map(|(_, _, idx)| idx).collect()
}

/// Distance in kilometres (haversine) from the user's location to a business.
/// Missing location or unknown business returns infinity so they sort last.
pub fn business_distance(origin: Option<(f32, f32)>, biz_idx: usize) -> f32 {
    let Some((lat, lng)) = origin else {
        return f32::INFINITY;
    };
    let shops = catalog::businesses();
    let Some(business) = shops.get(biz_idx) else {
        return f32::INFINITY;
    };
    distance_km(lat, lng, business.lat, business.lng)
}

/// Distance in kilometres from the user's location to the business that sells a
/// product. Unknown products or businesses return infinity.
pub fn product_business(idx: usize) -> Option<usize> {
    with_index(|index| index.product_business.get(idx).copied().flatten())
}

pub fn product_distance(origin: Option<(f32, f32)>, product_idx: usize) -> f32 {
    let biz_idx = with_index(|index| index.product_business.get(product_idx).copied().flatten());
    match biz_idx {
        Some(biz_idx) => business_distance(origin, biz_idx),
        None => f32::INFINITY,
    }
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
        assert_eq!(total, catalog::products().len());

        for (pos, category) in listed.iter().enumerate() {
            assert!(category.count > 0, "{} must have products", category.name);
            let products = category_products(pos + 1);
            assert_eq!(products.len(), category.count);
            assert_eq!(products.first().copied(), Some(category.first_idx));
            let first = &catalog::products()[category.first_idx];
            assert_eq!(first.category, category.name);
            assert_eq!(first.sector, category.sector);
            for &idx in products.iter() {
                assert_eq!(catalog::products()[idx].category, category.name);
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
        for (biz_idx, business) in catalog::businesses().iter().enumerate() {
            let listed = business_products(biz_idx);
            let expected: Vec<usize> = catalog::products()
                .iter()
                .enumerate()
                .filter(|(_, product)| product.business == business.name)
                .map(|(idx, _)| idx)
                .collect();
            assert_eq!(listed.as_ref(), expected.as_slice());
            assert!(!listed.is_empty(), "{} must have products", business.name);
        }
        assert!(business_products(catalog::businesses().len()).is_empty());
    }

    #[test]
    fn search_is_accent_insensitive_and_finds_nachos() {
        let nachos = search_products("Nachos de prueba");
        let nachos_idx = catalog::products()
            .iter()
            .position(|product| product.name == "Nachos de prueba")
            .expect("fixture includes Nachos de prueba");
        assert_eq!(nachos.first().copied(), Some(nachos_idx));

        let mut seen = vec![false; catalog::products().len()];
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
                .any(|&idx| catalog::products()[idx].business == "Panadería de prueba")
        );

        let pina = search_products("pina");
        assert!(!pina.is_empty());
        assert!(
            pina.iter()
                .any(|&idx| catalog::products()[idx].name.contains("piña"))
        );

        let fresa = search_products("fresa");
        assert!(!fresa.is_empty());
        assert!(
            fresa
                .iter()
                .any(|&idx| fold(&catalog::products()[idx].name).contains("fresa"))
        );
    }

    #[test]
    fn search_ranks_names_before_category_and_business() {
        let tacos = search_products("tacos");
        assert_eq!(catalog::products()[tacos[0]].name, "Tacos de prueba");

        let hits = search_products("pollo");
        assert!(!hits.is_empty());
        let pos_of = |predicate: fn(&catalog::Product) -> bool| {
            hits.iter()
                .position(|&idx| predicate(&catalog::products()[idx]))
                .expect("expected match in search results")
        };

        let name_hit = pos_of(|product| product.name == "Pollo asado de prueba");
        let category_only = pos_of(|product| {
            !fold(&product.name).contains("pollo")
                && fold(&product.category).contains("pollo")
                && !fold(&product.business).contains("pollo")
        });
        let business_only = pos_of(|product| {
            !fold(&product.name).contains("pollo")
                && !fold(&product.category).contains("pollo")
                && fold(&product.business).contains("pollo")
        });
        assert!(name_hit < category_only);
        assert!(category_only < business_only);
    }

    #[test]
    fn distances_use_user_point_haversine() {
        let origin = (9.9907_f32, -83.0359_f32);
        let business = &catalog::businesses()[0];
        let expected = distance_km(origin.0, origin.1, business.lat, business.lng);
        assert!((business_distance(Some(origin), 0) - expected).abs() < 1e-4);
        assert!(business_distance(None, 0).is_infinite());
        assert!(business_distance(Some(origin), catalog::businesses().len()).is_infinite());

        let nachos_idx = catalog::products()
            .iter()
            .position(|product| product.name == "Nachos de prueba")
            .unwrap();
        let nachos_business = catalog::businesses()
            .iter()
            .position(|biz| biz.name == catalog::products()[nachos_idx].business)
            .unwrap();
        assert_eq!(
            product_distance(Some(origin), nachos_idx),
            business_distance(Some(origin), nachos_business)
        );
        assert!(product_distance(Some(origin), catalog::products().len()).is_infinite());

        let items = catalog::products();
        let same_business = items
            .iter()
            .enumerate()
            .filter(|(_, product)| product.business == catalog::products()[nachos_idx].business)
            .map(|(idx, _)| idx);
        for idx in same_business {
            assert_eq!(
                product_distance(Some(origin), idx),
                product_distance(Some(origin), nachos_idx)
            );
        }
    }

    #[test]
    fn relevance_uses_proximity_only_within_the_same_indexed_rank() {
        let business = &catalog::businesses()[3];
        let origin = Some((business.lat, business.lng));
        let nearest = search_products_near("producto", origin);
        assert_eq!(nearest[0], 9, "first name prefix sold by this business");
        assert_eq!(search_products("producto")[0], 1);
        assert_eq!(search_products_near("prueba asado", origin), vec![0]);

        let closer = &catalog::businesses()[4];
        let hits = search_products_near("pollo", Some((closer.lat, closer.lng)));
        assert_eq!(hits[0], 0, "name beats the nearby business-name match");
    }
}
