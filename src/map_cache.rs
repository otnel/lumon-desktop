//! Persistent on-disk cache for map raster tiles.
//!
//! Tiles are public map imagery (never user data). Caching the viewport around
//! live couriers lets the Fleet map keep rendering recent areas offline and
//! avoids re-downloading the same tiles every time the panel opens. Paths use
//! only the layer key and numeric tile coordinates, so no user input reaches
//! the filesystem.

use std::fs;
use std::path::PathBuf;

const MAX_TILE_BYTES: usize = 2 * 1024 * 1024;

fn cache_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        return Some(
            PathBuf::from(appdata)
                .join("lumon-desktop")
                .join("map-cache"),
        );
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("lumon-desktop").join("map-cache"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Some(
            PathBuf::from(home)
                .join(".cache")
                .join("lumon-desktop")
                .join("map-cache"),
        );
    }
    None
}

fn tile_path(layer: &str, z: u8, x: i32, y: i32) -> Option<PathBuf> {
    if x < 0 || y < 0 || !layer.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let dir = cache_dir()?;
    Some(
        dir.join(layer)
            .join(z.to_string())
            .join(format!("{x}_{y}.tile")),
    )
}

pub fn read(layer: &str, z: u8, x: i32, y: i32) -> Option<Vec<u8>> {
    let path = tile_path(layer, z, x, y)?;
    let metadata = fs::metadata(&path).ok()?;
    if metadata.len() == 0 || metadata.len() > MAX_TILE_BYTES as u64 {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    (!bytes.is_empty() && bytes.len() <= MAX_TILE_BYTES).then_some(bytes)
}

pub fn write(layer: &str, z: u8, x: i32, y: i32, bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > MAX_TILE_BYTES {
        return false;
    }
    let Some(path) = tile_path(layer, z, x, y) else {
        return false;
    };
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    // Write to a sibling temp file then rename so a crash or concurrent reader
    // never observes a half-written tile.
    let tmp = path.with_extension(format!("tile.tmp-{}", std::process::id()));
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
