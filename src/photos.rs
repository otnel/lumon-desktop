//! Bundled photos for the marketplace home.
//!
//! - Catalog photos (products, businesses, category covers) come from
//!   `catalog.rs` snapshots in `assets/photos/{products,businesses,categories}`.
//! - `hero` is LUMON marketing photography (`assets/photos/landing-hero.webp`).
//!
//! Decoded off-thread by Rune's `ImageCache`; `Photos::ready` lets the headless
//! snapshot wait for decode before capturing.

use rune::{Image, ImageCache, Waker};

use crate::catalog;

pub struct Photos {
    _cache: ImageCache,
    hero: Image,
    map: Image,
    products: Vec<Image>,
    businesses: Vec<Image>,
    categories: Vec<Option<Image>>,
}

impl Photos {
    pub fn load(waker: Waker) -> Self {
        let cache = ImageCache::new(waker);
        let hero = cache.load_scaled(&include_bytes!("../assets/photos/landing-hero.webp")[..], 640.0, 2.0);
        let map = cache.load_scaled(&include_bytes!("../assets/photos/map-limon.webp")[..], 768.0, 2.0);
        let products = catalog::SNAPSHOT_PRODUCTS
            .iter()
            .map(|p| cache.load_scaled(p.image, 220.0, 2.0))
            .collect();
        let businesses = catalog::SNAPSHOT_BUSINESSES
            .iter()
            .map(|b| cache.load_scaled(b.image, 260.0, 2.0))
            .collect();
        let categories = catalog::CATEGORIES
            .iter()
            .map(|c| c.image.map(|bytes| cache.load_scaled(bytes, 64.0, 2.0)))
            .collect();
        Self {
            hero,
            map,
            products,
            businesses,
            categories,
            _cache: cache,
        }
    }

    pub fn hero(&self) -> &Image {
        &self.hero
    }

    pub fn map(&self) -> &Image {
        &self.map
    }

    pub fn product(&self, idx: usize) -> Option<&Image> {
        self.products.get(idx)
    }

    pub fn business(&self, idx: usize) -> Option<&Image> {
        self.businesses.get(idx)
    }

    pub fn category(&self, idx: usize) -> Option<&Image> {
        self.categories.get(idx).and_then(|img| img.as_ref())
    }

    pub fn ready(&self) -> bool {
        let done = |img: &Image| img.size().is_some() || img.error().is_some();
        done(&self.hero)
            && done(&self.map)
            && self.products.iter().all(done)
            && self.businesses.iter().all(done)
            && self.categories.iter().flatten().all(done)
    }
}
