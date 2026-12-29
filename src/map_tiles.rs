//! Shared OpenStreetMap raster tiling for map surfaces.
//!
//! Rasters are fetched one zoom level above the logical map zoom and drawn at
//! half the logical width/height. A 256×256 OSM tile then covers 128 logical
//! pixels, which stays sharp on 2× displays without a separate @2x tile server.

use rune::{El, SurfaceFit, el};

use crate::State;

pub(crate) const MAP_W: f32 = 768.0;
pub(crate) const MAP_H: f32 = 310.0;
const TILE_PX: f64 = 256.0;
const HI_DPI_SHIFT: u8 = 1;

/// Raster basemap layer. Minimal and dark use Esri's gray canvas (keyless,
/// no POIs/building noise); Streets is a balanced cartographic layer and
/// Standard is the full OpenStreetMap renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MapLayer {
    #[default]
    Minimal,
    Dark,
    Streets,
    Standard,
}

impl MapLayer {
    pub const ALL: [Self; 4] = [Self::Minimal, Self::Dark, Self::Streets, Self::Standard];

    pub fn key(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Dark => "dark",
            Self::Streets => "streets",
            Self::Standard => "standard",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "minimal" | "limpio" | "no-labels" | "no_labels" | "solo-calles" => {
                Some(Self::Minimal)
            }
            "dark" | "oscuro" => Some(Self::Dark),
            "streets" | "calles" | "street" => Some(Self::Streets),
            "standard" | "estandar" | "estándar" | "osm" => Some(Self::Standard),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Mínimo",
            Self::Dark => "Oscuro",
            Self::Streets => "Calles",
            Self::Standard => "OpenStreetMap",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Minimal => "Gris claro, sin POIs ni ruido; el menos detallado",
            Self::Dark => "Gris oscuro, sin POIs ni ruido",
            Self::Streets => "Calles y nombres con más contexto",
            Self::Standard => "Mapa completo de OpenStreetMap",
        }
    }

    pub fn tile_url(self, z: u8, tx: i32, ty: i32) -> String {
        match self {
            Self::Minimal => format!(
                "https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Base/MapServer/tile/{z}/{ty}/{tx}"
            ),
            Self::Dark => format!(
                "https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/{z}/{ty}/{tx}"
            ),
            Self::Streets => format!(
                "https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{z}/{ty}/{tx}"
            ),
            Self::Standard => format!("https://tile.openstreetmap.org/{z}/{tx}/{ty}.png"),
        }
    }

    pub fn attribution(self) -> &'static str {
        match self {
            Self::Minimal | Self::Dark => {
                "Esri, HERE, Garmin, © OpenStreetMap contributors, and the GIS user community"
            }
            Self::Streets => {
                "Sources: Esri, HERE, Garmin, USGS, Intermap, INCREMENT P, NRCan, Esri Japan, METI, Esri China (Hong Kong), Esri Korea, Esri (Thailand), NGCC, © OpenStreetMap contributors, and the GIS User Community"
            }
            Self::Standard => "© OpenStreetMap contributors",
        }
    }

    /// Highest logical zoom the provider has real tiles for. Tiles are fetched
    /// one level higher for 2× density, so Esri tops out at logical 15.
    pub fn max_display_zoom(self) -> u8 {
        match self {
            Self::Minimal | Self::Dark | Self::Streets => 15,
            Self::Standard => 18,
        }
    }
}

/// Default auto-fit detail. Neighborhood is the balanced default; wide shows
/// more context and close gives street-level detail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MapDetail {
    Wide,
    #[default]
    Neighborhood,
    Close,
}

impl MapDetail {
    pub const ALL: [Self; 3] = [Self::Wide, Self::Neighborhood, Self::Close];

    pub fn key(self) -> &'static str {
        match self {
            Self::Wide => "wide",
            Self::Neighborhood => "neighborhood",
            Self::Close => "close",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "wide" | "amplio" | "city" => Some(Self::Wide),
            "neighborhood" | "barrio" | "balanced" => Some(Self::Neighborhood),
            "close" | "cercano" | "street" => Some(Self::Close),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Wide => "Amplia",
            Self::Neighborhood => "Barrio",
            Self::Close => "Cercana",
        }
    }

    pub fn max_zoom(self) -> u8 {
        match self {
            Self::Wide => 12,
            Self::Neighborhood => 14,
            Self::Close => 15,
        }
    }

    pub fn fallback_zoom(self) -> u8 {
        match self {
            Self::Wide => 11,
            Self::Neighborhood => 13,
            Self::Close => 14,
        }
    }
}

pub(crate) fn tile_key(layer: MapLayer, z: u8, x: i32, y: i32) -> String {
    format!("tile/{}/{z}/{x}/{y}", layer.key())
}

/// Viewport projection for a tile-backed map centered on `(lat, lng)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TileView {
    pub tile_z: u8,
    start_x: f64,
    start_y: f64,
    world_w: f64,
    world_h: f64,
}

impl TileView {
    /// Build the viewport for a logical `display_zoom` map. `tile_z` is one
    /// level higher so the rendered image has 2× pixel density.
    pub fn centered(lat: f32, lng: f32, display_zoom: u8) -> Self {
        let tile_z = display_zoom
            .saturating_add(HI_DPI_SHIFT)
            .clamp(1, 19);
        let hi = (1u32 << HI_DPI_SHIFT) as f64;
        let world_w = MAP_W as f64 * hi;
        let world_h = MAP_H as f64 * hi;
        let (cx, cy) = crate::location::focus_px(lat, lng, tile_z);
        Self {
            tile_z,
            start_x: cx - world_w / 2.0,
            start_y: cy - world_h / 2.0,
            world_w,
            world_h,
        }
    }

    /// Project a coordinate to fractional `(x, y)` of the map viewport.
    pub fn project(&self, lat: f32, lng: f32) -> (f32, f32) {
        let (wx, wy) = crate::location::focus_px(lat, lng, self.tile_z);
        (
            ((wx - self.start_x) / self.world_w) as f32,
            ((wy - self.start_y) / self.world_h) as f32,
        )
    }

    /// Shift the viewport centre by a screen-pixel fraction of the rendered
    /// map (used by interactive map-home dragging).
    pub fn panned_center(
        &self,
        lat: f32,
        lng: f32,
        dx_frac: f32,
        dy_frac: f32,
    ) -> (f32, f32) {
        let (cx, cy) = crate::location::focus_px(lat, lng, self.tile_z);
        let wx = cx - dx_frac as f64 * self.world_w;
        let wy = cy - dy_frac as f64 * self.world_h;
        crate::location::lat_lng_from_px(wx, wy, self.tile_z)
    }

    /// Inclusive tile range covering the viewport, clamped to world bounds.
    pub fn tile_bounds(&self) -> (i32, i32, i32, i32) {
        let max = 1i32 << self.tile_z;
        let min_x = self.start_x.div_euclid(TILE_PX) as i32;
        let max_x = ((self.start_x + self.world_w) / TILE_PX).floor() as i32;
        let min_y = self.start_y.div_euclid(TILE_PX) as i32;
        let max_y = ((self.start_y + self.world_h) / TILE_PX).floor() as i32;
        (
            min_x.clamp(0, max - 1),
            max_x.clamp(0, max - 1),
            min_y.clamp(0, max - 1),
            max_y.clamp(0, max - 1),
        )
    }

    /// Whether this map is tile-backed. Interactive builds use tiles even
    /// while a new viewport is still loading, so panning/zooming never flashes
    /// the bundled fallback map. Headless/offline builds keep the static image
    /// until a tile actually exists.
    pub fn has_tiles(&self, s: &State) -> bool {
        s.cloud.enabled || s.photos.as_ref().is_some_and(|photos| photos.has_tiles())
    }

    fn tile_rect(&self, tz: u8, tx: i32, ty: i32) -> (f32, f32, f32, f32) {
        let scale = 1u64 << (self.tile_z.saturating_sub(tz));
        let span = TILE_PX * scale as f64;
        let x = tx as f64 * span;
        let y = ty as f64 * span;
        (
            ((x - self.start_x) / self.world_w) as f32,
            ((y - self.start_y) / self.world_h) as f32,
            (span / self.world_w) as f32,
            (span / self.world_h) as f32,
        )
    }

    /// Append the tile layer. Exact tiles paint on top; while they load,
    /// cached ancestors (zoom in) and children (zoom out) cover their true
    /// bounds so panning/zooming never shows a bare background. The bundled
    /// raster is used only in headless/offline builds.
    pub fn layer(&self, mut map: El, s: &State, key_prefix: &str, fallback_key: &str) -> El {
        if !self.has_tiles(s) {
            return map.child(match s.photos.as_ref() {
                Some(photos) => el()
                    .key(fallback_key)
                    .inert()
                    .w_full()
                    .h_full()
                    .pixels_fit(photos.map().pixels(), SurfaceFit::Fill),
                None => el().key(fallback_key).inert().w_full().h_full(),
            });
        }
        let Some(photos) = s.photos.as_ref() else {
            return map;
        };
        let layer = s.map_layer;
        let (min_x, max_x, min_y, max_y) = self.tile_bounds();
        let mut ancestors: Vec<(u8, i32, i32)> = Vec::new();
        let mut children: Vec<(u8, i32, i32)> = Vec::new();
        let mut exact: Vec<(i32, i32)> = Vec::new();
        let mut seen: std::collections::HashSet<(u8, i32, i32)> =
            std::collections::HashSet::new();
        for ty in min_y..=max_y {
            for tx in min_x..=max_x {
                if photos
                    .tile(&tile_key(layer, self.tile_z, tx, ty))
                    .is_some()
                {
                    exact.push((tx, ty));
                    continue;
                }
                let mut covered = false;
                for pz in (0..self.tile_z).rev() {
                    let shift = self.tile_z - pz;
                    let px = tx >> shift;
                    let py = ty >> shift;
                    if photos.tile(&tile_key(layer, pz, px, py)).is_some() {
                        if seen.insert((pz, px, py)) {
                            ancestors.push((pz, px, py));
                        }
                        covered = true;
                        break;
                    }
                }
                if !covered && self.tile_z < 19 {
                    let cz = self.tile_z + 1;
                    for dx in 0..2 {
                        for dy in 0..2 {
                            let cx = tx * 2 + dx;
                            let cy = ty * 2 + dy;
                            if photos.tile(&tile_key(layer, cz, cx, cy)).is_some()
                                && seen.insert((cz, cx, cy))
                            {
                                children.push((cz, cx, cy));
                            }
                        }
                    }
                }
            }
        }
        for (tz, tx, ty) in ancestors.into_iter().chain(children.into_iter()) {
            let Some(tile) = photos.tile(&tile_key(layer, tz, tx, ty)) else {
                continue;
            };
            let (fx, fy, fw, fh) = self.tile_rect(tz, tx, ty);
            map = map.child(
                el().key(format!("{key_prefix}-fallback-{tz}-{tx}-{ty}"))
                    .inert()
                    .absolute_frac(fx, fy)
                    .w_frac(fw)
                    .h_frac(fh)
                    .child(
                        el().key(format!("{key_prefix}-fallback-img"))
                            .w_full()
                            .h_full()
                            .pixels_fit(tile.pixels(), SurfaceFit::Fill),
                    ),
            );
        }
        for (tx, ty) in exact {
            let Some(tile) = photos.tile(&tile_key(layer, self.tile_z, tx, ty)) else {
                continue;
            };
            let fx = ((tx as f64 * TILE_PX - self.start_x) / self.world_w) as f32;
            let fy = ((ty as f64 * TILE_PX - self.start_y) / self.world_h) as f32;
            map = map.child(
                el().key(format!("{key_prefix}-tile-{tx}-{ty}"))
                    .inert()
                    .absolute_frac(fx, fy)
                    .w_frac((TILE_PX / self.world_w) as f32)
                    .h_frac((TILE_PX / self.world_h) as f32)
                    .child(
                        el().key(format!("{key_prefix}-tile-img"))
                            .w_full()
                            .h_full()
                            .pixels_fit(tile.pixels(), SurfaceFit::Fill),
                    ),
            );
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hi_dpi_view_keeps_same_geographic_projection() {
        let lat = 9.9907;
        let lng = -83.0359;
        let view = TileView::centered(lat, lng, 15);
        assert_eq!(view.tile_z, 16);
        let (x, y) = view.project(lat, lng);
        assert!((x - 0.5).abs() < 0.0001);
        assert!((y - 0.5).abs() < 0.0001);
        let (min_x, max_x, min_y, max_y) = view.tile_bounds();
        assert!(max_x >= min_x && max_y >= min_y);
        assert!(max_x - min_x <= 8 && max_y - min_y <= 4);
    }
}
