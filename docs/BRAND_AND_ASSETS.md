# Brand and assets

**Last reviewed:** 2026-12-26

## Status

LUMON Desktop ships with a small set of original project assets plus one
OpenStreetMap-derived fallback map. Marketplace businesses, products, and
photos come from the live LUMON API at runtime and are cached locally; they are
not bundled in the repository.

`LICENSE` and `NOTICE.md` define the terms for the project's original source
code and documentation. They do not grant trademark rights. The root inventory
is [`ASSETS.md`](../ASSETS.md), and the directory layout is
[`assets/README.md`](../assets/README.md).

## Brand

- **B3 Beacon mark.** The mark in `src/icons.rs` (`BEACON`) and
  `assets/icons/` is the project's own two-panel vector brand mark, used for
  LUMON Desktop and its app icons/favicons/platform layers.
- **LUMON name and identity.** "LUMON", "LUMON Desktop", the LUMON wordmark, the
  bundle identifier `com.lumon.desktop`, and the app icon are project product
  identifiers. No registered-trademark claim is made.
- **No endorsement.** Use of names such as Rune, Anomaly, Inter, Lucide,
  Feather, OpenStreetMap, Nominatim, Esri, HERE, Garmin, OpenTunnel, Rust,
  SQLite, Tokio, or Axum is for attribution or interoperability only. It does
  not imply sponsorship, endorsement, or partnership. No third-party logo,
  trademark, or brand asset is bundled by this project.

## Asset inventory

| Asset group | Files | Status | Notes |
|---|---|---|---|
| `assets/icons/*` | 28 image files + `README.md` | **Project brand** | B3 Beacon mark, vector marks, app icons, favicons, touch icon, and adaptive layers; also embedded via `rune.toml`, `build.rs`/`resources/windows/lumon.rc`, and `src/main.rs`. |
| `src/icons.rs` `BEACON` constant | source | **Project brand** | Project mark; Lucide/Feather stroke glyphs in the same file are separately credited in `THIRD_PARTY_NOTICES.md`. |
| `assets/photos/map-limon.webp` | 1 | **OpenStreetMap-derived** | Static raster map of Limón rendered from OpenStreetMap tiles. Keep the "© OpenStreetMap contributors" attribution wherever it is shown; document tile source, capture date, and provider terms; verify ODbL produced-work and tile-provider compliance before public redistribution. |
| `assets/photos/coconut.webp`, `assets/photos/landing/coconut-{town,base,scooter}.webp` | 4 | **Project artwork (provenance unconfirmed)** | Limón coconut-world landing artwork from the LUMON marketing set (same source as web `pipa.webp`) plus its three alpha-partitioned parallax layers. Excluded from public credits and not redistributed until provenance/trademark is confirmed. |
| `src/catalog.rs` | source | **Project code** | Runtime catalog overlay and synthetic `#[cfg(test)]` fixtures; production builds ship no bundled marketplace data. |
| `docs/screenshots/*.webp` | 7 | **Documentation capture** | Captured from the live desktop app against the LUMON API; not bundled in the executable. |
| Remote catalog/business images | runtime | **Not in repo** | Fetched and cached from the LUMON API at runtime; rights belong to uploaders/operator and are governed by applicable LUMON terms. |
| Legacy catalog/hero/media files | removed | **Removed** | Removed from the current tree after the API-only catalog and live-hero migration; historical copies remain in git history and must not be re-imported without documented rights. |

## Before public redistribution

1. **Map layer** — document `map-limon.webp` source tiles, provider, date, and
   zoom levels; retain the OpenStreetMap attribution and confirm redistribution
   terms.
2. **Runtime media** — do not bundle marketplace photos or business logos in the
   repository; they are fetched from the API and cached on the user's machine.
3. **Removed history** — the legacy catalog photos, hero photo, and media
   captures remain in older git commits. Do not re-import them without
   documented provenance; rewrite history separately if a clean-history release
   is required.
4. **Trademark** — no registered-trademark claim is made in this repository; a
   formal trademark search is an optional legal follow-up for the project's own
   name and mark.

## Adding assets

Do not add third-party photos, media, logos, or icons without recording source,
author, license/permission, and trademark status in `ASSETS.md`. Prefer live API
assets or original project-authored UI over bundled imagery.

## Related documents

- [`ASSETS.md`](../ASSETS.md) — asset inventory
- [`assets/README.md`](../assets/README.md) — bundled asset layout and notes
- [`assets/icons/README.md`](../assets/icons/README.md) — mark geometry and file map
- [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) — third-party licenses and service terms
- [`docs/LICENSING.md`](LICENSING.md) — project licensing and release checklist
