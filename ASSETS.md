# Assets

**Last reviewed:** 2026-12-26

This is the root inventory of binary and visual assets bundled with, or used
to document, LUMON Desktop. It is **not a license grant**: `LICENSE` and
`NOTICE.md` define the terms for the project's original materials and do not
grant trademark rights.

For the brand discussion, see [`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).
For the directory layout, see [`assets/README.md`](assets/README.md) and
[`assets/icons/README.md`](assets/icons/README.md). Third-party licenses and
map terms are in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

## Status legend

| Status | Meaning |
|---|---|
| **Project brand** | Original LUMON Desktop brand mark, icons and app-icon layers used by this project; no third-party source and no registered-trademark claim. |
| **OpenStreetMap-derived** | Third-party-derived map raster; keep attribution and verify provider/ODbL terms. |
| **Documented third-party** | Third-party component with a documented license/attribution. |
| **Project code** | Original source code covered by the repository's `LICENSE` + `NOTICE.md`. |
| **Documentation capture** | Screenshot captured from the live app for documentation; not bundled in the executable. |
| **Removed** | Deleted from the current tree; historical copies remain in git history. |
| **Not in repo** | Fetched or generated at runtime; not bundled here. |

## Inventory

| Path | Count | Status | Notes |
|---|---|---|---|
| `assets/icons/*` | 28 image files (+ `README.md`) | **Project brand** | B3 Beacon mark, vector marks, app icons, favicons (`favicon.ico`), Windows icon (`icon.ico`), touch icon, and Android adaptive layers. Original LUMON Desktop brand assets; see [`assets/icons/README.md`](assets/icons/README.md). Also covers the `BEACON` constant in `src/icons.rs` and icon embedding via `rune.toml`, `build.rs`/`resources/windows/lumon.rc`, and `src/main.rs`. No registered-trademark claim; no third-party logo or mark is used. |
| `assets/photos/map-limon.webp` | 1 | **OpenStreetMap-derived** | Static raster map of Limón rendered from OpenStreetMap tiles (used by `src/location.rs` / `src/photos.rs`). Keep "© OpenStreetMap contributors" attribution; document tile source/date/provider; verify ODbL produced-work and tile-provider terms before redistribution. |
| `assets/photos/coconut.webp` | 1 | **Project artwork** | Source Limón coconut-world landing artwork from the LUMON marketing set (same file as the web `pipa.webp`); kept as the canonical source artwork. |
| `assets/photos/landing/coconut-{town,base,scooter}.webp` | 3 | **Project artwork** | Alpha-partitioned parallax layers derived from `assets/photos/coconut.webp` for the landing cover (`src/landing.rs`, loaded by `src/photos.rs`): town/palms behind, coconut body + road in the middle, delivery scooter in front. Same provenance/trademark status as the source artwork; do not redistribute until confirmed. |
| `assets/fonts/OpenMono-*.ttf` + `OFL.txt` | 5 TTFs + license | **Documented third-party** | OpenMono Regular, Medium, SemiBold, Bold and ExtraBold (Anomaly, SIL OFL 1.1; upstream `anomalyco/openmono` dev commit `6a91729ee0fcdd22894bac658db77145cf128401`). Bundled UI typeface; see `THIRD_PARTY_NOTICES.md` and `assets/fonts/OFL.txt`. |
| `assets/fonts/SpaceGrotesk.ttf` + `OFL-SpaceGrotesk.txt` | 1 TTF + license | **Documented third-party** | Space Grotesk variable display face (The Space Grotesk Project Authors, SIL OFL 1.1; `google/fonts` `ofl/spacegrotesk`). Landing wordmark only; see `THIRD_PARTY_NOTICES.md` and `assets/fonts/OFL-SpaceGrotesk.txt`. |
| `src/icons.rs` (stroke glyphs) | source | **Documented third-party** | Lucide ISC + Feather MIT icon geometry; recorded in `THIRD_PARTY_NOTICES.md` section 2. The `BEACON` constant in the same file is the project brand mark. |
| `src/catalog.rs` (runtime catalog) | source | **Project code** | Runtime catalog overlay (live API catalog + local merchant overlay) and synthetic `#[cfg(test)]` fixtures. Production builds ship no bundled businesses/products. |
| `docs/screenshots/*.webp` | 7 | **Documentation capture** | Captured from the live desktop app against the LUMON API for the README (Cliente catalog + Fleet Node Courier admin views); they depict live catalog/Fleet data and images whose rights belong to their uploaders/operator. Not bundled in the executable. |
| Remote catalog/business images | runtime | **Not in repo** | Fetched from the LUMON API at runtime; rights belong to uploaders/operator and are governed by applicable LUMON terms. Not credited as project assets. |
| Legacy catalog photos (`assets/photos/{products,businesses,categories}/*`) | removed | **Removed** | Deleted from the current tree after the live API catalog migration; production builds neither embed nor reference them. Historical copies remain in git history. |
| Legacy `assets/photos/landing-hero.webp` | removed | **Removed** | Hero now uses the live catalog product photo; the old bundled photo was deleted from the current tree. Historical copies remain in git history. |
| Legacy `assets/media/*` | removed | **Removed** | Demo/marketing captures (`lumon-desktop.png`, `lumon-update-wave.mp4`) deleted from the current tree. Historical copies remain in git history. |

**Bundled file counts:** 5 files under `assets/photos/` (`map-limon.webp`,
`coconut.webp`, and the 3 parallax layers under `landing/`), 6 fonts plus 2
license texts under `assets/fonts/`, no files under `assets/media/`, and 28
icon image files plus `assets/icons/README.md` under `assets/icons/`.

## Removed history

The legacy catalog photos, bundled hero photo, demo media, and catalog
generator were removed from the current tree after the API-only catalog and
live hero migration. Copies remain in older git commits; do not re-import them
without documented provenance and redistribution rights. Removing a file from
the current tree does not remove it from existing git history.

## Adding assets

Do not add photos, media, logos, icons, or generated artwork without recording
their source, author, license/permission, and trademark status. Prefer live API
assets or original project-authored UI over bundled imagery. If provenance is
not documented, keep the file out of the public repository.

## Provenance record template

Every new external asset needs a record before it can be credited or treated
as public:

```text
Asset path:
Author / source:
License or written permission (evidence path):
Date confirmed:
Trademark check (marks/icons):
Model / property release (photos):
Attribution text required:
Replacement needed: yes / no
```

## Related documents

- [`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md) — brand/trademark notes and asset inventory
- [`assets/README.md`](assets/README.md) — directory layout and asset notes
- [`assets/icons/README.md`](assets/icons/README.md) — mark geometry and usage notes
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — third-party licenses and map terms
- [`docs/LICENSING.md`](docs/LICENSING.md) — licensing overview and release checklist
