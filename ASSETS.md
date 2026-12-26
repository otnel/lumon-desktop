# Assets

**Last reviewed:** 2026-12-25

This is the root inventory of binary and visual assets bundled with, or used
to document, LUMON Desktop. It records which assets are cleared for public
credits and redistribution and which are not. It is **not a license grant**:
`LICENSE` and `NOTICE.md` do not establish provenance, ownership, or
trademark clearance for unverified imagery or marks.

For the full brand/trademark discussion and clearance plan, see
[`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md). For the directory
layout, see [`assets/README.md`](assets/README.md) and
[`assets/icons/README.md`](assets/icons/README.md). Third-party licenses and
map terms are in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

## Status legend

| Status | Meaning |
|---|---|
| **Excluded** | Unverified provenance/trademark; excluded from public credits and acknowledgements; must not be redistributed or reused as a public asset until confirmed. |
| **OpenStreetMap-derived** | Third-party-derived map raster; keep attribution and verify provider/ODbL terms. |
| **Documented third-party** | Third-party component with a documented license/attribution. |
| **Not in repo** | Fetched or generated at runtime; not bundled here. |

## Inventory

| Path | Count | Status | Notes / required action |
|---|---|---|---|
| `assets/icons/*` | 28 image files (+ `README.md`) | **Excluded** | B3 Beacon mark, vector marks, app icons, favicons (`favicon.ico`), Windows icon (`icon.ico`), touch icon, and Android adaptive layers. Provenance and trademark clearance not verified. See [`assets/icons/README.md`](assets/icons/README.md). Replace or clear before release; also covers the `BEACON` constant in `src/icons.rs` and icon embedding via `rune.toml`, `build.rs`/`resources/windows/lumon.rc`, and `src/main.rs`. |
| `assets/photos/products/p00.webp` … `p67.webp` | 68 | **Excluded** | Catalog product photos (real uploads, resized and bundled; see `src/catalog.rs`). Photographer/merchant permission, releases, and copyright status not documented. Replace or obtain written licenses before release. |
| `assets/photos/businesses/b0.webp` … `b5.webp` | 6 | **Excluded** | Business photos. Provenance and permission not documented. Replace or obtain written licenses/releases. |
| `assets/photos/categories/*.webp` | 10 | **Excluded** | Category cover photos. Provenance not documented. Replace or obtain licenses. |
| `assets/photos/landing-hero.webp` | 1 | **Excluded** | Home hero photograph loaded by `src/photos.rs`. Source, license, and model/property releases not documented. Replace or obtain written permission. |
| `assets/media/lumon-desktop.png` | 1 | **Excluded** | Demo/marketing capture; may show excluded UI and brand marks. Confirm ownership or replace after clearance. |
| `assets/media/lumon-update-wave.mp4` | 1 | **Excluded** | Demo/marketing video capture; may show excluded brand marks. Confirm ownership and any audio/music licenses or replace. |
| `promo/` | local scratch | **Excluded** (not tracked) | Local promo captures/audio. Not part of the tracked repository; do not publish or credit unless every underlying asset is cleared. |
| `assets/photos/map-limon.webp` | 1 | **OpenStreetMap-derived** | Static raster map of Limón rendered from OpenStreetMap tiles (used by `src/location.rs` / `src/photos.rs`). Keep "© OpenStreetMap contributors" attribution; document tile source/date/provider; verify ODbL produced-work and tile-provider terms before redistribution. |
| `src/icons.rs` (stroke glyphs) | source | **Documented third-party** | Lucide ISC + Feather MIT icon geometry; recorded in `THIRD_PARTY_NOTICES.md` section 2. The `BEACON` constant in the same file is an **Excluded** project mark. |
| `src/catalog.rs` (generated snapshot) | source | **Excluded** (embedded content) | Generated catalog snapshot embedding the product/business/category photos and real marketplace business/product data. Treat as unverified third-party content; regenerate after photo/data rights are confirmed. |
| Remote catalog/business images | runtime | **Not in repo** | Fetched from the LUMON API at runtime; rights belong to uploaders/operator and are governed by applicable LUMON terms. Not credited as project assets. |

**Bundled file counts:** 86 files under `assets/photos/` (68 products + 6
businesses + 10 categories + `landing-hero.webp` + `map-limon.webp`),
2 files under `assets/media/`, and 28 icon image files plus
`assets/icons/README.md` under `assets/icons/`.

## Exclusion from public credits

The following assets are **excluded from public credits and
acknowledgements** (including [`ACKNOWLEDGEMENTS.md`](ACKNOWLEDGEMENTS.md) and
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)):

- `assets/photos/products/*`
- `assets/photos/businesses/*`
- `assets/photos/categories/*`
- `assets/photos/landing-hero.webp`
- `assets/media/*`
- the B3 Beacon mark and every icon/favicon/platform layer in
  `assets/icons/*`
- the `BEACON` constant in `src/icons.rs`
- the embedded content in `src/catalog.rs`
- local `promo/` scratch material

They are **not redistributed as public assets** and must not be reused,
reproduced, republished, sublicensed, or redistributed until provenance and
trademark status are confirmed. No rights are granted or implied by their
presence in this repository, by `LICENSE`, or by any public credit file, and
no rights or credits are invented here.

Removing a file from a future commit does not remove it from existing git
history; see the git history caveat in
[`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).

## Required before public release

1. **Clear or replace the B3 Beacon and all app icons/favicons** — record
   authorship/assignment, license/permission, and trademark search results;
   otherwise replace the mark and regenerate `assets/icons/*`, the `BEACON`
   path in `src/icons.rs`, `rune.toml` bundle icon, `build.rs` /
   `resources/windows/lumon.rc`, and `src/main.rs` runtime icon. Re-capture
   media afterward.
2. **Clear or replace catalog photos, hero photo, and media** — obtain written
   licenses/permissions and releases, or use original/commissioned/licensed
   replacements; strip unnecessary metadata; record everything below.
3. **Confirm the basis for catalog data** — business names, addresses,
   product text, prices, and ratings in `src/catalog.rs` are third-party
   marketplace content, not project-owned. Confirm they may be bundled or
   update/remove the snapshot.
4. **Confirm `map-limon.webp` provenance and terms** — document source tiles,
   date, and provider; keep the OpenStreetMap attribution; verify
   redistribution is permitted.
5. **Keep this file and `docs/BRAND_AND_ASSETS.md` current** — update both
   when an asset is cleared, replaced, or added.

## Provenance record template

Every new or cleared asset needs a record before it can be credited or
treated as public:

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

## Adding assets

Do not add photos, media, logos, icons, or generated artwork without
recording their source, author, license/permission, and trademark status. If
provenance is not documented, keep the file out of the public repository and
off the public credits list.

## Related documents

- [`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md) — brand/trademark caveat and clearance plan
- [`assets/README.md`](assets/README.md) — directory layout and asset exclusion notice
- [`assets/icons/README.md`](assets/icons/README.md) — mark geometry and clearance caveat
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — third-party licenses and map terms
- [`docs/LICENSING.md`](docs/LICENSING.md) — licensing overview and release checklist
