# Licensing

**Last reviewed:** 2026-12-25

## Project position

LUMON Desktop is **source-available with a usage restriction**, not OSI
open-source software. The project's licensing is a two-document pair:

1. [`LICENSE`](../LICENSE) — the MIT License text, Copyright (c) 2026 Otnel.
2. [`NOTICE.md`](../NOTICE.md) — an additional restriction that applies to
   Otnel's original source code and documentation ("Project Materials") and
   prohibits use by Anthropic/Claude and related products and agents.

Do not describe the project as "open source" in repository metadata, release
notes, app copy, or marketing. Third-party components remain under their own
licenses; the project's restriction does not override them.

## What each legal document covers

| Document | Covers | Does not cover |
|---|---|---|
| [`LICENSE`](../LICENSE) | MIT license text for the Project Materials | Third-party components; trademarks |
| [`NOTICE.md`](../NOTICE.md) | Source-available restriction, scope, and relationship to `LICENSE` | Third-party license terms; trademark rights |
| [`ACKNOWLEDGEMENTS.md`](../ACKNOWLEDGEMENTS.md) | Human-readable thanks and attribution pointers | License obligations or grants (see `THIRD_PARTY_NOTICES.md`) |
| [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) | Third-party components, licenses, notices, and external service terms | Otnel's Project Materials (including project brand assets) |
| [`ASSETS.md`](../ASSETS.md) | Bundled and runtime asset inventory, provenance record, and removed-legacy notes | Rights or licenses for remote marketplace media |
| [`docs/BRAND_AND_ASSETS.md`](BRAND_AND_ASSETS.md) | Brand/trademark notes and asset inventory | Registered-trademark clearance or ownership claims |

`src/catalog.rs` is project code (runtime catalog overlay plus synthetic
`#[cfg(test)]` fixtures). Production builds ship no bundled catalog data;
live marketplace content comes from the API and its disk cache. The legacy
catalog photo sets were removed from the current tree; any historical copies
in git history are not re-imported without documented rights (see
[`ASSETS.md`](../ASSETS.md)).

## Project Materials vs third-party components

**Project Materials (covered by `LICENSE` + `NOTICE.md`):**

- Otnel-authored source code under `src/`, the Fleet crates under
  `fleet/crates/`, `build.rs`, and helper scripts authored for this project.
- Otnel-authored documentation, including this page, the root README, and
  repository docs.
- The project's original configuration, workflows, and build metadata.

**Third-party components (their own licenses apply):**

- Rune and all Rune workspace crates (MIT; `rune-svg` MIT AND BSD-3-Clause;
  `rune-text-fonts` MIT AND OFL-1.1), including bundled Inter and any
  Rune-bundled cursor bitmaps and Win32 bindings.
- Lucide and Feather icon geometry used in `src/icons.rs` (ISC / MIT).
- Rust crates in the root `Cargo.lock` (mixed permissive licenses), including
  `ring`/BoringSSL, rustls, webpki-root-certs, SQLite, rusqlite, Tokio, Axum,
  OpenTunnel, and the ICU4X family.
- Map data and services: OpenStreetMap (ODbL 1.0), Esri ArcGIS Online
  basemaps with HERE/Garmin attribution, and Nominatim.
- Runtime content fetched from remote services (for example remote catalog
  or business images), which is not bundled in this repository and belongs
  to its respective uploaders or service operator.
- The B3 Beacon mark, `assets/icons/*`, `assets/photos/map-limon.webp`'s
  OpenStreetMap attribution requirement, and other items listed in
  [`ASSETS.md`](../ASSETS.md) and [`docs/BRAND_AND_ASSETS.md`](BRAND_AND_ASSETS.md):
  project brand assets are original project materials and the map retains its
  third-party attribution terms.

**Conflict rule:** if a third-party license grants you rights in a
third-party component, `NOTICE.md` does not take them away. If a summary in
`THIRD_PARTY_NOTICES.md` conflicts with an upstream license, the upstream
license governs that component.

## Cargo metadata alignment

### Current state (reviewed 2026-12-27)

- **Root [`Cargo.toml`](../Cargo.toml):** the package sets version `0.3.3`,
  `publish = false`, `repository = "https://github.com/otnel/lumon-desktop"`,
  `readme = "README.md"`, and `license-file = "LICENSE"`. No bare SPDX
  `license` token is set, because the LICENSE carries the additional NOTICE
  restriction.
- **Workspace [`Cargo.toml`](../Cargo.toml):** `[workspace.package]` sets the
  shared Fleet crate version `0.3.3`, `edition = "2021"`,
  `license-file = "LICENSE"`, `publish = false`, and `repository =
  "https://github.com/otnel/lumon-desktop"`. All four Fleet crates inherit
  these workspace fields; `fleet-transport` also sets `publish = false`
  explicitly. The desktop package sets `edition = "2024"` directly.
- **Lockfile:** the single root `Cargo.lock` contains package names, versions
  (`0.3.3` for the desktop and Fleet crates), checksums, and dependency edges,
  but no license text.
- **README:** the License section states source-available, MIT plus the
  `NOTICE.md` restriction.
- **In-app Ajustes:** the Datos card shows `MIT + NOTICE · código disponible`
  plus a credits line pointing at `ACKNOWLEDGEMENTS.md` and
  `THIRD_PARTY_NOTICES.md`.

### Why this alignment matters

Cargo's standard `license = "MIT"` field cannot express the `NOTICE.md`
restriction. A bare SPDX `MIT` token makes tooling and package scanners report
the project as ordinary MIT open-source software, which contradicts the
project decision. Keep `publish = false` so nothing is published to crates.io
under an inaccurate license, and keep `license-file` pointing at the
repository `LICENSE` so the restriction travels with the metadata. Cargo
metadata is a pointer to the license file, not the complete license statement.
Do not weaken or remove `NOTICE.md` to make metadata simpler; if the project
ever intends true OSI MIT licensing, that is a separate decision requiring
removal of the restriction.

## Assets and provenance

- **Project brand:** the B3 Beacon mark, the `BEACON` constant in
  `src/icons.rs`, and the icon/favicon/platform layers under `assets/icons/*`
  are original LUMON Desktop brand assets. No registered-trademark claim is
  made. See [`ASSETS.md`](../ASSETS.md) and
  [`docs/BRAND_AND_ASSETS.md`](BRAND_AND_ASSETS.md).
- **Removed legacy assets:** the bundled catalog photos, hero photo, demo
  media, and catalog generator were removed from the current tree; copies in
  git history are not re-imported without documented rights.
- **Runtime media:** marketplace images are fetched and cached from the LUMON
  API at runtime; rights belong to their uploaders/operator.
- `assets/photos/map-limon.webp` is an OpenStreetMap-derived raster: keep the
  "© OpenStreetMap contributors" attribution and document/confirm its tile
  source and provider terms before public redistribution.

## Release checklist — notices, legal, and assets

Run this before every public release and whenever dependencies, the Rune pin,
map providers, or assets change.

1. **Project status wording** — confirm README, release notes, app copy, and
   contributor docs describe the project as source-available (not
   open-source), and point to `LICENSE` + `NOTICE.md`.
2. **Cargo metadata** — align root and Fleet manifests with the source-available
   position (see above); keep `publish = false`; confirm no crate is published
   to crates.io under plain MIT.
3. **Asset inventory** - keep `ASSETS.md` and `docs/BRAND_AND_ASSETS.md` current
   for the project brand assets, map raster, removed legacy files, and runtime
   media; clear any excluded rows in `ASSETS.md` before a public release. Do
   not re-import removed catalog/hero/media files without documented rights;
   remember that removing a file from a future commit does not remove it from
   existing git history.
4. **Third-party inventory** - review the root `Cargo.lock` and the Rune pin
   (`705c95710c6ed650dcb5888081542f3efbd27a1e`); inspect new/changed direct
   dependencies and their license files; update `THIRD_PARTY_NOTICES.md`
   (including the "Last reviewed" date) and `ACKNOWLEDGEMENTS.md`.
5. **Rune notices** — if the Rune revision changes, re-read its
   `THIRD_PARTY_NOTICES.md` and license files at the new revision. Confirm
   whether the native build still ships Inter only or also ships IBM Plex
   Mono (IBM Plex is conditional on browser WASM in current Rune).
6. **Map and geocoding terms** — verify OpenStreetMap attribution and Tile
   Usage Policy compliance (including on-disk tile caching), the exact Esri
   `copyrightText` attribution for each ArcGIS service used and whether
   keyless access is permitted for the release, and Nominatim Usage Policy
   compliance (User-Agent, rate limit, caching). Update `MapLayer::attribution()`
   and all map attribution surfaces if required.
7. **Release attachments** - `.github/workflows/release.yml` builds one
   self-contained `lumon-desktop.exe` (with the Fleet Node sidecar embedded),
   also attaches `fleet-node.exe` for the signed updater manifest plus
   `manifest.json`, `manifest.sig`, and `LICENSE`, `NOTICE.md`,
   `ACKNOWLEDGEMENTS.md`, `THIRD_PARTY_NOTICES.md`, `PRIVACY.md`, and
   `SECURITY.md`, and runs legal/asset gates plus both test suites before
   publishing. Re-check that list whenever a document is renamed.
8. **Verification** - run `cargo metadata --locked` against the root
   workspace, check the root `Cargo.lock`, grep for "open-source" and bare
   "MIT" claims, confirm asset docs match the current tree, confirm no
   removed legacy asset was re-imported or credited, check relative links, and
   confirm no secrets or personal data were added.
9. **Legal review** — before the first public release, have counsel review
   the `NOTICE.md` restriction scope/enforceability, trademark risk for the
   LUMON and B3 Beacon names/marks, ODbL/Esri/Nominatim/tile-provider
   compliance, and the photo/media permissions. This document is a project
   record, not legal advice.

## Known unresolved items

- **Asset provenance:** legacy catalog photos, the bundled hero photo, demo
  media, and the catalog generator were removed from the current tree and
  remain in git history. The B3 Beacon mark and app icons are project brand
  assets; no registered-trademark claim is made.
- **Map providers:** Esri keyless access and exact required attribution;
  Nominatim rate limiting/caching; OpenStreetMap tile policy for on-disk
  caching and production load; `map-limon.webp` tile provenance.
- **Release packaging:** legal notices are attached to GitHub Releases; a
  bundled in-app licenses view beyond the Ajustes → Datos credits line is still
  optional follow-up work.
- **Notice completeness:** crate copyright lines for the full transitive
  dependency graph are not enumerated one by one in
  `THIRD_PARTY_NOTICES.md`; ship upstream license files from crate archives
  in the release notice bundle as the authoritative copy.
