//! Photo loading for the marketplace and maps.
//!
//! Catalog and hero imagery comes from the live LUMON API. Encoded bytes are
//! kept small and in memory; decoded images are created lazily on first view
//! (off-thread by Rune's `ImageCache`) at card or large display size, with
//! bounded LRU caches so a full catalog never keeps every full-size bitmap
//! resident. `map-limon.webp` is the bundled OSM fallback and `coconut.webp`
//! is the bundled Limón world for the landing cover. `Photos::ready` lets the
//! headless snapshot wait for decode before capturing.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use rune::{Image, ImageCache, Waker};

use crate::catalog;

/// Decode targets assume 2x displays, matching Rune's image API guidance.
const IMAGE_SCALE: f32 = 2.0;
/// Card and list imagery: at most 512 px on the longest side.
const CARD_PT: f32 = 256.0;
/// Hero, banner and product-detail imagery: at most 1024 px on the longest side.
const LARGE_PT: f32 = 512.0;
/// Bounded number of decoded card images kept resident (~1 MiB each at 512 px).
const CARD_CACHE_CAP: usize = 48;
/// Bounded number of decoded hero/banner images kept resident (~4-5 MiB each).
const LARGE_CACHE_CAP: usize = 8;
/// After the window rests, keep only the most recent images likely on screen.
const REST_CARD_KEEP: usize = 24;
const REST_LARGE_KEEP: usize = 4;
/// Keep the live map bounded while a courier moves across tile boundaries.
const TILE_CACHE_CAP: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RemoteSize {
    Card,
    Large,
}

impl RemoteSize {
    fn cap(self) -> usize {
        match self {
            Self::Card => CARD_CACHE_CAP,
            Self::Large => LARGE_CACHE_CAP,
        }
    }
}

/// Decoded images in least-recently-used order. Encoded bytes live in
/// `Photos::remote_bytes`, so an evicted image can be decoded again if shown later.
#[derive(Default)]
struct LruImages {
    entries: HashMap<String, Image>,
    order: VecDeque<String>,
}

impl LruImages {
    fn get(&mut self, key: &str) -> Option<Image> {
        let image = self.entries.get(key)?.clone();
        self.touch(key);
        Some(image)
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|entry| entry == key)
            && let Some(entry) = self.order.remove(pos)
        {
            self.order.push_back(entry);
        }
    }

    fn insert(&mut self, key: String, image: Image, cap: usize) {
        if self.entries.contains_key(&key)
            && let Some(pos) = self.order.iter().position(|entry| *entry == key)
        {
            self.order.remove(pos);
        }
        self.entries.insert(key.clone(), image);
        self.order.push_back(key);
        self.evict_to(cap);
    }

    fn remove(&mut self, key: &str) {
        if self.entries.remove(key).is_some()
            && let Some(pos) = self.order.iter().position(|entry| entry == key)
        {
            self.order.remove(pos);
        }
    }

    fn evict_to(&mut self, keep: usize) {
        while self.entries.len() > keep {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    #[cfg(test)]
    fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }
}

pub struct Photos {
    _cache: ImageCache,
    map: Image,
    landing_town: Image,
    landing_base: Image,
    landing_scooter: Image,
    thumbnails: RefCell<VecDeque<((bool, usize), Image)>>,
    /// Encoded media received for remote URLs, kept so evicted images can be decoded again.
    remote_bytes: HashMap<String, Arc<[u8]>>,
    remote_cards: RefCell<LruImages>,
    remote_large: RefCell<LruImages>,
    tiles: HashMap<String, Image>,
    tile_order: VecDeque<String>,
}

impl Photos {
    pub fn load(waker: Waker) -> Self {
        let cache = ImageCache::new(waker);
        let map = cache.load_scaled(
            &include_bytes!("../assets/photos/map-limon.webp")[..],
            768.0,
            2.0,
        );
        let landing_town = cache.load_scaled(
            &include_bytes!("../assets/photos/landing/coconut-town.webp")[..],
            480.0,
            2.0,
        );
        let landing_base = cache.load_scaled(
            &include_bytes!("../assets/photos/landing/coconut-base.webp")[..],
            480.0,
            2.0,
        );
        let landing_scooter = cache.load_scaled(
            &include_bytes!("../assets/photos/landing/coconut-scooter.webp")[..],
            480.0,
            2.0,
        );
        let photos = Self {
            map,
            landing_town,
            landing_base,
            landing_scooter,
            thumbnails: RefCell::default(),
            remote_bytes: HashMap::new(),
            remote_cards: RefCell::default(),
            remote_large: RefCell::default(),
            tiles: HashMap::new(),
            tile_order: VecDeque::new(),
            _cache: cache,
        };
        // Rune settles snapshots before the first virtual tile is mounted.
        // Warm the bounded fixture window only for snapshot/headless test runs.
        if crate::host_mode::is_snapshot_mode() {
            for idx in 0..catalog::products().len().min(96) {
                photos.thumbnail(false, idx);
            }
            for idx in 0..catalog::businesses().len().min(32) {
                photos.thumbnail(true, idx);
            }
        }
        photos
    }

    pub fn map(&self) -> &Image {
        &self.map
    }

    pub fn landing_town(&self) -> &Image {
        &self.landing_town
    }

    pub fn landing_base(&self) -> &Image {
        &self.landing_base
    }

    pub fn landing_scooter(&self) -> &Image {
        &self.landing_scooter
    }

    /// Stores encoded remote media without decoding it. Tiles keep their own
    /// immediate decode path because only the visible map viewport requests them.
    pub fn load_remote(&mut self, key: &str, bytes: Vec<u8>, _scaled: bool) {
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
            return;
        }
        if bytes.is_empty() {
            return;
        }
        if self
            .remote_bytes
            .get(key)
            .is_some_and(|cached| cached.as_ref() == bytes.as_slice())
        {
            return;
        }
        self.remote_bytes
            .insert(key.to_string(), Arc::<[u8]>::from(bytes));
        self.remote_cards.borrow_mut().remove(key);
        self.remote_large.borrow_mut().remove(key);
    }

    fn decoded_remote(&self, key: &str, size: RemoteSize) -> Option<Image> {
        let cache = match size {
            RemoteSize::Card => &self.remote_cards,
            RemoteSize::Large => &self.remote_large,
        };
        if let Some(image) = cache.borrow_mut().get(key) {
            return Some(image);
        }
        let bytes = self.remote_bytes.get(key)?.clone();
        let image = match size {
            RemoteSize::Card => self._cache.load_scaled(bytes, CARD_PT, IMAGE_SCALE),
            RemoteSize::Large => self._cache.load_scaled(bytes, LARGE_PT, IMAGE_SCALE),
        };
        cache
            .borrow_mut()
            .insert(key.to_string(), image.clone(), size.cap());
        Some(image)
    }

    /// Card/list-sized remote image, decoded on first request.
    pub fn remote(&self, key: &str) -> Option<Image> {
        self.decoded_remote(key, RemoteSize::Card)
    }

    pub fn tile(&self, key: &str) -> Option<&Image> {
        self.tiles.get(key)
    }

    pub fn has_tiles(&self) -> bool {
        !self.tiles.is_empty()
    }

    /// Drops older decoded images while the window is resting. Encoded bytes
    /// stay available so images are decoded again the next time they are drawn.
    pub fn trim_idle(&mut self) {
        self.remote_cards.borrow_mut().evict_to(REST_CARD_KEEP);
        self.remote_large.borrow_mut().evict_to(REST_LARGE_KEEP);
    }

    /// Releases every decoded remote image under OS memory pressure.
    pub fn trim_all(&mut self) {
        self.remote_cards.borrow_mut().clear();
        self.remote_large.borrow_mut().clear();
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
            .and_then(|url| self.decoded_remote(&url, RemoteSize::Card))
            .or_else(|| self.thumbnail(false, idx))
    }

    /// Full-width product imagery (home hero, product detail modal).
    pub fn product_large(&self, idx: usize) -> Option<Image> {
        catalog::product_image_url(idx)
            .and_then(|url| self.decoded_remote(&url, RemoteSize::Large))
            .or_else(|| self.thumbnail(false, idx))
    }

    pub fn business(&self, idx: usize) -> Option<Image> {
        catalog::business_image_url(idx)
            .and_then(|url| self.decoded_remote(&url, RemoteSize::Card))
            .or_else(|| self.thumbnail(true, idx))
    }

    /// Full-width business imagery (hero, storefront banner, business covers).
    pub fn business_large(&self, idx: usize) -> Option<Image> {
        catalog::business_image_url(idx)
            .and_then(|url| self.decoded_remote(&url, RemoteSize::Large))
            .or_else(|| self.thumbnail(true, idx))
    }

    pub fn ready(&self) -> bool {
        let done = |img: &Image| img.size().is_some() || img.error().is_some();
        done(&self.map)
            && done(&self.landing_town)
            && done(&self.landing_base)
            && done(&self.landing_scooter)
            && self
                .thumbnails
                .borrow()
                .iter()
                .all(|(_, image)| done(image))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON_48: &[u8] = include_bytes!("../assets/icons/lumon-app-icon-48.png");
    const ICON_64: &[u8] = include_bytes!("../assets/icons/lumon-app-icon-64.png");

    #[test]
    fn landing_layers_are_valid_webp_assets() {
        for bytes in [
            &include_bytes!("../assets/photos/landing/coconut-town.webp")[..],
            &include_bytes!("../assets/photos/landing/coconut-base.webp")[..],
            &include_bytes!("../assets/photos/landing/coconut-scooter.webp")[..],
        ] {
            assert!(bytes.len() > 4_000);
            assert_eq!(&bytes[..4], b"RIFF".as_slice());
            assert_eq!(&bytes[8..12], b"WEBP".as_slice());
        }
    }

    fn test_photos() -> Photos {
        let waker: Waker = Arc::new(|| {});
        Photos::load(waker)
    }

    #[test]
    fn remote_bytes_wait_for_a_view_before_decoding() {
        let mut photos = test_photos();
        let key = "https://example.test/media/a";
        photos.load_remote(key, ICON_64.to_vec(), true);

        assert_eq!(photos.remote_bytes.len(), 1);
        assert!(photos.remote_cards.borrow().entries.is_empty());
        assert!(photos.remote_large.borrow().entries.is_empty());

        let card = photos.remote(key).expect("card image decodes on request");
        assert_eq!(card.wait(), Ok([64, 64]));
        assert_eq!(photos.remote_cards.borrow().entries.len(), 1);
        assert!(photos.remote_large.borrow().entries.is_empty());

        let large = photos
            .decoded_remote(key, RemoteSize::Large)
            .expect("large image decodes on request");
        assert_eq!(large.wait(), Ok([64, 64]));
        assert_eq!(photos.remote_large.borrow().entries.len(), 1);
    }

    #[test]
    fn duplicate_media_keeps_decoded_images_but_changed_media_invalidates_them() {
        let mut photos = test_photos();
        let key = "https://example.test/media/b";
        photos.load_remote(key, ICON_64.to_vec(), true);
        let _ = photos.remote(key);
        assert!(photos.remote_cards.borrow().contains(key));

        photos.load_remote(key, ICON_64.to_vec(), true);
        assert!(photos.remote_cards.borrow().contains(key));

        photos.load_remote(key, ICON_48.to_vec(), true);
        assert!(!photos.remote_cards.borrow().contains(key));
        let updated = photos.remote(key).expect("updated image decodes again");
        assert_eq!(updated.wait(), Ok([48, 48]));
    }

    #[test]
    fn decoded_caches_are_bounded_lru_and_reload_from_retained_bytes() {
        let mut photos = test_photos();
        for idx in 0..=CARD_CACHE_CAP {
            let key = format!("https://example.test/card/{idx}");
            photos.load_remote(&key, ICON_48.to_vec(), true);
            let _ = photos.remote(&key);
        }
        {
            let cards = photos.remote_cards.borrow();
            assert_eq!(cards.entries.len(), CARD_CACHE_CAP);
            assert!(!cards.contains("https://example.test/card/0"));
            assert!(cards.contains(&format!("https://example.test/card/{CARD_CACHE_CAP}")));
        }
        // Requesting an evicted image decodes it again from the retained bytes.
        assert!(photos.remote("https://example.test/card/0").is_some());
        {
            let cards = photos.remote_cards.borrow();
            assert_eq!(cards.entries.len(), CARD_CACHE_CAP);
            assert!(cards.contains("https://example.test/card/0"));
            assert!(!cards.contains("https://example.test/card/1"));
        }

        for idx in 0..=LARGE_CACHE_CAP {
            let key = format!("https://example.test/large/{idx}");
            photos.load_remote(&key, ICON_64.to_vec(), true);
            let _ = photos.decoded_remote(&key, RemoteSize::Large);
        }
        {
            let large = photos.remote_large.borrow();
            assert_eq!(large.entries.len(), LARGE_CACHE_CAP);
            assert!(!large.contains("https://example.test/large/0"));
            assert!(large.contains(&format!("https://example.test/large/{LARGE_CACHE_CAP}")));
        }
    }

    #[test]
    fn rest_and_memory_trims_drop_decoded_images_but_keep_encoded_bytes() {
        let mut photos = test_photos();
        let total = REST_CARD_KEEP + 12;
        for idx in 0..total {
            let key = format!("https://example.test/trim/{idx}");
            photos.load_remote(&key, ICON_48.to_vec(), true);
            let _ = photos.remote(&key);
            let _ = photos.decoded_remote(&key, RemoteSize::Large);
        }
        photos.trim_idle();
        assert_eq!(photos.remote_cards.borrow().entries.len(), REST_CARD_KEEP);
        assert_eq!(photos.remote_large.borrow().entries.len(), REST_LARGE_KEEP);
        assert_eq!(photos.remote_bytes.len(), total);

        photos.trim_all();
        assert!(photos.remote_cards.borrow().entries.is_empty());
        assert!(photos.remote_large.borrow().entries.is_empty());
        assert_eq!(photos.remote_bytes.len(), total);
        assert!(photos.remote("https://example.test/trim/0").is_some());
    }
}
