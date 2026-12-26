# Brand and assets

**Last reviewed:** 2026-12-25

## Status

LUMON Desktop's brand marks and bundled imagery are **not cleared for public
redistribution**. Until provenance, ownership, and trademark status are
confirmed, the assets listed below are:

- **excluded from public credits and acknowledgements** (including
  [`ACKNOWLEDGEMENTS.md`](../ACKNOWLEDGEMENTS.md) and
  [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md));
- **not licensed or redistributed as public assets**; and
- **not to be reused, reproduced, republished, sublicensed, or redistributed**
  without confirmation.

No rights are granted or implied by their presence in the repository, by
`LICENSE`, by `NOTICE.md`, or by any public credit file. No rights or credits
are invented here. The asset inventory lives in [`ASSETS.md`](../ASSETS.md)
and [`assets/README.md`](../assets/README.md).

## Brand and trademark caveat

- **B3 Beacon mark.** The mark in `src/icons.rs` (`BEACON`) and
  `assets/icons/` is a vector reconstruction of a user-approved raster
  concept. [`assets/icons/README.md`](../assets/icons/README.md) states that
  shape similarity and trademark clearance are **not verified**, and that the
  vector is a precise reconstruction, not an export of an original design
  source. No claim is made that Fibonacci ratios govern the geometry.
- **LUMON name and identity.** "LUMON", "LUMON Desktop", the LUMON wordmark,
  the bundle identifier `com.lumon.desktop`, and the app icon are product
  identifiers used by this project. Ownership, trademark registrability, and
  freedom to operate have not been documented in this repository. Do not
  describe them as registered or cleared trademarks.
- **No endorsement.** Use of names such as Rune, Anomaly, Inter, Lucide,
  Feather, OpenStreetMap, Nominatim, Esri, HERE, Garmin, OpenTunnel, Rust,
  SQLite, Tokio, or Axum is for attribution or interoperability only. It does
  not imply sponsorship, endorsement, or partnership. No third-party logo,
  trademark, or brand asset is licensed by this project.
- **Third-party marks in imagery.** Catalog photos and media may depict
  third-party packaging, storefronts, brands, or people. Any such marks remain
  the property of their owners and are not cleared by this repository.

## Excluded, unverified assets

| Asset group | Files | Status | Why excluded / action needed |
|---|---|---|---|
| `assets/photos/products/*.webp` | 68 | **Excluded** | Real catalog product uploads (resized); photographer/merchant permission and property/model releases not documented. Replace or obtain written licenses and record provenance. |
| `assets/photos/businesses/*.webp` | 6 | **Excluded** | Business photos; provenance and permission not documented. Replace or obtain written licenses/releases. |
| `assets/photos/categories/*.webp` | 10 | **Excluded** | Category cover photos; provenance not documented. Replace or obtain licenses. |
| `assets/photos/landing-hero.webp` | 1 | **Excluded** | Marketing hero photograph (`src/photos.rs`); source, license, and model/property releases not documented. Replace or obtain written permission. |
| `assets/media/lumon-desktop.png` | 1 | **Excluded** | Demo/marketing capture; may show excluded UI and brand marks. Confirm ownership or replace after clearance. |
| `assets/media/lumon-update-wave.mp4` | 1 | **Excluded** | Demo/marketing video capture; may show excluded brand marks. Confirm ownership and any audio/music licenses or replace. |
| `assets/icons/*` | 28 image files + `README.md` | **Excluded** | B3 Beacon mark, vector marks, app icons, favicons, touch icon, and adaptive layers; provenance and trademark clearance not verified. Replace or clear. |
| `src/icons.rs` `BEACON` constant | source | **Excluded** (mark portion) | Embeds the B3 Beacon path; the executable/bundle icon also embeds it. Replace if the mark is not cleared. Lucide/Feather stroke glyphs in the same file are separately credited. |
| `src/catalog.rs` generated snapshot | source | **Excluded** (embedded content) | Embeds the unverified catalog photos plus real marketplace business/product data (names, addresses, prices, descriptions, ratings). Treat as unverified third-party content, not project-owned. |
| `promo/` (untracked local scratch) | local only | **Excluded** | Promo captures and audio generated locally; not part of the tracked repository. Do not publish or credit without clearance of every underlying asset. |

### Third-party-derived asset (not project-owned)

| Asset | Status | Requirement |
|---|---|---|
| `assets/photos/map-limon.webp` | **OpenStreetMap-derived** | Static raster map of Limón rendered from OpenStreetMap tiles. Keep the "© OpenStreetMap contributors" attribution wherever it is shown; document tile source, capture date, and provider terms; verify ODbL produced-work and tile-provider compliance before public redistribution. See `THIRD_PARTY_NOTICES.md` section 3.1. |

## What must be confirmed or replaced before public release

1. **B3 Beacon and app icons**
   - Document authorship/assignment or a license permitting redistribution;
   - run a trademark search and record the result for the mark and the
     "LUMON" name;
   - if cleared, record evidence in this file and `ASSETS.md`, and keep the
     app-icon generation reproducible;
   - if not cleared, replace the mark with an original cleared design and
     regenerate every asset in `assets/icons/` (SVGs, PNG sizes, `.ico`,
     favicon, touch icon, adaptive layers), the `BEACON` constant in
     `src/icons.rs`, the `rune.toml` bundle icon, the Windows resource embedded
     by `build.rs` (`resources/windows/lumon.rc` -> `assets/icons/icon.ico`),
     and the runtime icon in `src/main.rs`. Re-capture screenshots and media
     afterward.
   - Note: `rune.toml` and `build.rs` embed the icon into builds; a binary
     built with an uncleared mark still contains that mark.
2. **Catalog photos (68 product, 6 business, 10 category)**
   - Obtain written permission/license from the photographer, merchant, or
     rights holder, or replace with original, commissioned, or stock-licensed
     images;
   - record model/property releases where applicable and confirm no
     third-party logos/brands appear without permission;
   - strip unnecessary EXIF metadata and confirm no personal data leaks;
   - regenerate `src/catalog.rs` / assets via the catalog script, and record
     every replacement in the provenance ledger below.
3. **`landing-hero.webp`**
   - Document source, author, license/permission, and releases, or commission
     a replacement.
4. **`assets/media/*`**
   - Document ownership of the capture, recording, and any audio; obtain
     music licenses if applicable; if the clip shows excluded assets, replace
     or re-capture after those assets are cleared. Do not publish until then.
5. **Catalog data in `src/catalog.rs`**
   - Confirm the basis for reproducing business names, addresses, coordinates,
     product text, prices, ratings, and photos; treat the snapshot as
     third-party marketplace content, not project-owned data. Update or
     replace it if the underlying rights or terms do not permit bundling.
6. **Remote content**
   - Catalog/business images fetched at runtime from the LUMON API are not in
     this repository. Their rights belong to the uploaders/operator and are
     governed by the applicable LUMON terms; do not credit them as project
     assets or redistribute them in the repo.
7. **`map-limon.webp`**
   - Document source tiles, provider, date, and zoom levels; retain OSM
     attribution; confirm redistribution is permitted under the tile
     provider's terms and ODbL; consider regenerating from a licensed provider.

## Public-credit policy

- Excluded assets are never listed in `ACKNOWLEDGEMENTS.md` or
  `THIRD_PARTY_NOTICES.md` as credits to third parties, and the project does
  not claim ownership of them.
- Only third-party components with a documented license or attribution
  requirement are credited (Rune, Inter, Lucide/Feather, OpenStreetMap,
  Esri/HERE/Garmin, Nominatim, OpenTunnel, Rust crates, and so on).
- If an excluded asset is later cleared and its license requires attribution,
  record the provenance in `ASSETS.md` and add the attribution there and, if
  required, in `ACKNOWLEDGEMENTS.md`; never invent a rights holder or license.
- `assets/icons/README.md` and `assets/README.md` are descriptive documents,
  not license grants.

## Provenance ledger (template)

Record every cleared asset before it is credited or relied on:

```text
Asset path:
What it is:
Author / source:
License or written permission (attach evidence path):
Evidence stored at:
Date confirmed:
Trademark check (for marks/icons):
Model / property release (for photos): not applicable / path
Attribution text required:
Replacement needed: yes / no
```

An asset without a completed ledger entry is treated as unverified and
excluded from public credits and redistribution.

## Git history caveat

Removing an asset in a future commit does not remove it from existing git
history. If provenance or trademark clearance is not confirmed, treat the
repository and its history as **not cleared** for public redistribution, and
coordinate history/publication decisions with the maintainer before making
the repository public.

## Related documents

- [`ASSETS.md`](../ASSETS.md) — asset inventory and status
- [`assets/README.md`](../assets/README.md) — bundled asset layout and exclusion notice
- [`assets/icons/README.md`](../assets/icons/README.md) — mark geometry and clearance caveat
- [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) — third-party licenses and service terms
- [`docs/LICENSING.md`](LICENSING.md) — project licensing and release checklist
