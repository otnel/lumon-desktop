//! Bundled photos for the marketplace home.
//!
//! - Catalog photos (products, businesses, category covers) come from
//!   `catalog.rs` snapshots in `assets/photos/{products,businesses,categories}`.
//! - `hero` is LUMON marketing photography (`assets/photos/landing-hero.webp`).
//!
//! Decoded off-thread by Rune's `ImageCache`; `Photos::ready` lets the headless
//! snapshot wait for decode before capturing.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use rune::{Image, ImageCache, Waker};

use crate::catalog;

pub struct Photos {
    _cache: ImageCache,
    hero: Image,
    map: Image,
    thumbnails: RefCell<VecDeque<((bool, usize), Image)>>,
    remote: HashMap<String, Image>,
    tiles: HashMap<String, Image>,
    tile_order: VecDeque<String>,
}

/// Keep the live map bounded while a courier moves across tile boundaries.
const TILE_CACHE_CAP: usize = 256;

impl Photos {
    pub fn load(waker: Waker) -> Self {
        let cache = ImageCache::new(waker);
        let hero = cache.load_scaled(&include_bytes!("../assets/photos/landing-hero.webp")[..], 640.0, 2.0);
        let map = cache.load_scaled(&include_bytes!("../assets/photos/map-limon.webp")[..], 768.0, 2.0);
        let photos = Self {
            hero,
            map,
            thumbnails: RefCell::default(),
            remote: HashMap::new(),
            tiles: HashMap::new(),
            tile_order: VecDeque::new(),
            _cache: cache,
        };
        // Rune settles snapshots before the first virtual tile is mounted.
        // Warm the bounded fixture window only for headless runs.
        if rune::is_headless() {
            for idx in 0..catalog::products().len().min(96) {
                photos.thumbnail(false, idx);
            }
            for idx in 0..catalog::businesses().len().min(32) {
                photos.thumbnail(true, idx);
            }
        }
        photos
    }

    pub fn hero(&self) -> &Image {
        &self.hero
    }

    pub fn map(&self) -> &Image {
        &self.map
    }

    pub fn load_remote(&mut self, key: &str, bytes: Vec<u8>, scaled: bool) {
        if key.starts_with("tile/") {
            let image = self._cache.load(bytes);
            // Touch on (re)load so the FIFO behaves as an LRU for returned views.
            if let Some(pos) = self.tile_order.iter().position(|entry| entry == key) {
                self.tile_order.remove(pos);
            }
            self.tile_order.push_back(key.to_string());
            self.tiles.insert(key.to_string(), image);
            while self.tiles.len() > TILE_CACHE_CAP {
                let Some(oldest) = self.tile_order.pop_front() else {
                    break;
                };
                self.tiles.remove(&oldest);
            }
        } else {
            let image = if scaled {
                self._cache.load_scaled(bytes, 512.0, 2.0)
            } else {
                self._cache.load(bytes)
            };
            self.remote.insert(key.to_string(), image);
        }
    }

    pub fn remote(&self, key: &str) -> Option<&Image> {
        self.remote.get(key)
    }

    pub fn tile(&self, key: &str) -> Option<&Image> {
        self.tiles.get(key)
    }

    pub fn has_tiles(&self) -> bool {
        !self.tiles.is_empty()
    }

    // Clone the lightweight Rune handle. Eviction never invalidates a mounted tile.
    fn thumbnail(&self, business: bool, idx: usize) -> Option<Image> {
        let key = (business, idx);
        let mut images = self.thumbnails.borrow_mut();
        let image = if let Some(pos) = images.iter().position(|entry| entry.0 == key) {
            images.remove(pos)?.1
        } else {
            let (bytes, width) = if business {
                (catalog::businesses().get(idx)?.image, 260.0)
            } else {
                (catalog::products().get(idx)?.image, 220.0)
            };
            if bytes.is_empty() {
                return None;
            }
            self._cache.load_scaled(bytes, width, 2.0)
        };
        images.push_back((key, image.clone()));
        if images.len() > 128 {
            images.pop_front();
        }
        Some(image)
    }

    pub fn product(&self, idx: usize) -> Option<Image> {
        catalog::product_image_url(idx)
            .and_then(|url| self.remote.get(&url).cloned())
            .or_else(|| self.thumbnail(false, idx))
    }

    pub fn business(&self, idx: usize) -> Option<Image> {
        catalog::business_image_url(idx)
            .and_then(|url| self.remote.get(&url).cloned())
            .or_else(|| self.thumbnail(true, idx))
    }

    pub fn ready(&self) -> bool {
        let done = |img: &Image| img.size().is_some() || img.error().is_some();
        done(&self.hero)
            && done(&self.map)
            && self.thumbnails.borrow().iter().all(|(_, image)| done(image))
    }
}
