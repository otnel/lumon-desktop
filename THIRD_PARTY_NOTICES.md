# Third-Party Notices

**Last reviewed:** 2026-12-25

LUMON Desktop is **source-available**, not open-source software. Otnel's own
source code and documentation are covered by [`LICENSE`](LICENSE) together
with [`NOTICE.md`](NOTICE.md). This file covers **third-party components**
used by the desktop app and the Fleet Node workspace. Third-party components
remain under their own licenses and terms; `NOTICE.md` does not override,
limit, or modify those licenses.

## How to read this file

- Component versions come from the root [`Cargo.lock`](Cargo.lock) at the
  review date above, plus the pinned Rune revision in
  [`Cargo.toml`](Cargo.toml).
- License texts are reproduced below where practical. Longer texts are
  linked instead of copied; exact upstream texts should be fetched from the
  linked source or the package archive when preparing a release.
- License declarations were checked with `cargo metadata` against the root
  Cargo workspace and the local Cargo registry. If an upstream package's license
  or notice differs from a summary here, **the upstream license governs**.
- Nothing in this file implies endorsement by any third party, and no
  third-party trademark rights are granted.
- The B3 Beacon mark, the `BEACON` glyph in `src/icons.rs`, and the icons
  under `assets/icons/*` are original LUMON Desktop project brand assets, not
  third-party components, and are not credited here as third-party work; see
  [`ASSETS.md`](ASSETS.md) and [`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).
  Removed legacy catalog photos, the old bundled hero photo, `assets/media/*`,
  and historical copies in git history are not re-imported without documented
  rights.

## Summary of principal components

| Component | Version / source | License / terms | Where used |
|---|---|---|---|
| Rune (Anomaly) | git `705c95710c6ed650dcb5888081542f3efbd27a1e` | MIT; `rune-svg` MIT AND BSD-3-Clause; `rune-text-fonts` MIT AND OFL-1.1 | Desktop UI, rendering, images, text |
| OpenMono | font files in `assets/fonts/OpenMono-*.ttf` (upstream `anomalyco/openmono` dev commit `6a91729ee0fcdd22894bac658db77145cf128401`, release 1.002) | SIL OFL 1.1 | Bundled desktop UI typeface (Regular, Medium, SemiBold, Bold, ExtraBold) |
| Space Grotesk | `assets/fonts/SpaceGrotesk.ttf` from `google/fonts` `ofl/spacegrotesk/SpaceGrotesk[wght].ttf` | SIL OFL 1.1 | Landing wordmark display face only |
| Inter | bundled inside Rune (Regular, Medium, SemiBold) | SIL OFL 1.1 | Rune's built-in fallback faces; replaced at runtime by OpenMono in this app |
| IBM Plex Mono | bundled by Rune for browser `wasm32` only | SIL OFL 1.1 | Not shipped by this native desktop build; conditional |
| Lucide / Feather | inline geometry in `src/icons.rs` | ISC (Lucide) + MIT (Feather portions / Cole Bemis) | Stroke icon set |
| OpenStreetMap | map data and standard tiles | ODbL 1.0; © OpenStreetMap contributors | Standard map layer, geocoding, `map-limon.webp` |
| Esri / HERE / Garmin | ArcGIS Online raster basemaps | Esri terms; attribution required | Minimal, Dark, Streets map layers |
| Nominatim | nominatim.openstreetmap.org | OSMF Nominatim Usage Policy; ODbL results | Address and place geocoding |
| OpenTunnel | `opentunnel` 0.6.2 | MIT | Optional Fleet Node transport |
| ring / BoringSSL / once_cell | `ring` 0.17.14 | Apache-2.0 AND ISC; BoringSSL Apache-2.0; once_cell MIT OR Apache-2.0 | Cryptography and TLS |
| rustls family | `rustls` 0.23.49, `rustls-webpki` 0.103.17, `webpki-root-certs` 1.0.12 | Apache-2.0 OR ISC OR MIT; ISC; CDLA-Permissive-2.0 | TLS and certificate verification |
| SQLite / SQLCipher / rusqlite | SQLCipher via `rusqlite` 0.44.0 (`libsqlite3-sys` 0.41.0, `bundled-sqlcipher-vendored-openssl`, `sqlcipher-src` 421.0.0) + OpenSSL (`openssl-sys` 0.9.116, `openssl-src` 300.6.1+3.6.3) | SQLite public domain; SQLCipher BSD-3-Clause-style; `sqlcipher-src` MIT AND BSD-3-Clause AND blessing AND WTFPL; OpenSSL Apache-2.0; rusqlite/libsqlite3-sys/openssl-src MIT | Fleet Node storage |
| ICU4X / Unicode | ICU4X 2.4.0 family | Unicode-3.0 | IDNA and normalization |
| Tokio / Axum / Tower / Hyper | `tokio` 1.55.0, `axum` 0.8.9, `tower` 0.5.3, `hyper` 1.13.1 | MIT / MIT OR Apache-2.0 | Async runtime and Fleet HTTP/WebSocket |
| Rust crate ecosystem | 341 root `Cargo.lock` entries (including 5 workspace crates) | Mixed permissive licenses (see below) | Root workspace (desktop + Fleet crates) |

---

## 1. Rune framework (Anomaly)

LUMON Desktop is built with **Rune**, a GPU-rendered Rust UI framework by
Anomaly, pinned in the root `Cargo.toml` to commit
`705c95710c6ed650dcb5888081542f3efbd27a1e`
(<https://github.com/anomalyco/rune>).

The root lockfile resolves the following Rune workspace packages, all under
Rune's workspace `MIT` license unless noted:

`rune`, `rune-a11y`, `rune-alloc`, `rune-codecs`, `rune-core`,
`rune-cpu-boot`, `rune-dbus`, `rune-deflate`, `rune-devtools`, `rune-edit`,
`rune-el`, `rune-font`, `rune-gpu`, `rune-host`, `rune-hunspell`,
`rune-image`, `rune-jpeg`, `rune-json`, `rune-justify`, `rune-layout`,
`rune-media-av`, `rune-media-surface`, `rune-motion`, `rune-objc`,
`rune-paint`, `rune-present`, `rune-preview`, `rune-render-core`,
`rune-render-fx`, `rune-runtime`, `rune-runtime-a11y`, `rune-runtime-paint`,
`rune-shape`, `rune-shell`, `rune-spell`, `rune-staging`, `rune-svg`,
`rune-text`, `rune-text-fonts`, `rune-text-raster`, `rune-text-types`,
`rune-time`, `rune-transfer`, `rune-unicode`, `rune-unix`, `rune-vector`,
`rune-vk-ffi`, `rune-wayland`, `rune-webp`, `rune-wgsl`, `rune-wgsl-gpu`,
`rune-win-com`, `rune-win32`, `rune-window`, `rune-x11`, `rune-xkb`, and
`procwatch`.

Two Rune crates carry additional license components:

- **`rune-svg`** declares `MIT AND BSD-3-Clause`. Its `src/path_stroke`
  module is derived from Skia / `tiny-skia-path` under the BSD 3-Clause
  License (copyright notices listed in Appendix C). The full upstream text
  is at `crates/rune-svg/LICENSE-BSD-3-CLAUSE` in the Rune repository at the
  pinned revision.
- **`rune-text-fonts`** declares `MIT AND OFL-1.1` because it bundles the
  Inter and (on browser `wasm32`) IBM Plex Mono fonts under the SIL Open Font
  License 1.1.

### 1.1 Rune MIT License

Copyright (c) 2026 Anomaly. Full text in Appendix A.

### 1.2 Rune third-party notices at the pinned revision

Rune's own
[`THIRD_PARTY_NOTICES.md`](https://github.com/anomalyco/rune/blob/705c95710c6ed650dcb5888081542f3efbd27a1e/THIRD_PARTY_NOTICES.md)
is the authoritative notice file for that revision; the relevant portions
for this build are summarized below.

#### Inter (bundled sans font)

Rune bundles `Inter-Regular.ttf`, `Inter-Medium.ttf`, and
`Inter-SemiBold.ttf` for native builds.

- **Copyright:** Copyright (c) 2016 The Inter Project Authors
  (<https://github.com/rsms/inter>)
- **License:** SIL Open Font License, Version 1.1 — full text in Appendix D.
- Upstream notice: `crates/rune/assets/Inter-LICENSE.txt` in Rune.

#### OpenMono (bundled app typeface)

`src/main.rs` passes five upright OpenMono TTF files from
`assets/fonts/` to Rune's `AppSpec::fonts` and uses OpenMono as the default
sans and mono interface family, replacing Rune's built-in Inter faces at
runtime unless the user chooses another bundled or installed font in Ajustes.

- **Copyright:** Copyright (c) 2015-2026, Renzhi Li (aka. Belleve Invis,
  belleve@typeof.net); Copyright (c) 2025, Ahmed Hatem; Copyright (c) 2026,
  Anomaly.
- **License:** SIL Open Font License, Version 1.1 - full text in
  [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt) and Appendix D.
- **Source:** <https://github.com/anomalyco/openmono> (dev branch commit
  `6a91729ee0fcdd22894bac658db77145cf128401`, release 1.002), files
  `fonts/OpenMono/ttf/OpenMono-{Regular,Medium,SemiBold,Bold,ExtraBold}.ttf`.
- **Built on:** Iosevka by Belleve Invis; Anomaly's Punch type editor.

#### Space Grotesk (landing wordmark)

The landing wordmark uses `Family::Named("Space Grotesk")` with the bundled
variable TTF `assets/fonts/SpaceGrotesk.ttf` (obtained from
`google/fonts` `ofl/spacegrotesk/SpaceGrotesk[wght].ttf` on 2026-12-26).
It is also offered as an optional bundled interface font in Ajustes; the
default interface typeface remains OpenMono.

- **Copyright:** Copyright 2020 The Space Grotesk Project Authors
  (<https://github.com/floriankarsten/space-grotesk>).
- **License:** SIL Open Font License, Version 1.1 - full text in
  [`assets/fonts/OFL-SpaceGrotesk.txt`](assets/fonts/OFL-SpaceGrotesk.txt) and
  Appendix D.

#### IBM Plex Mono (conditional - browser WASM builds only)

Rune bundles `IBMPlexMono-Regular.ttf` only for browser `wasm32` targets
(the `embedded-mono` feature has no effect on native or WASI targets). This
native Windows desktop build does **not** ship IBM Plex Mono. It is listed
for completeness so that a future WASM target or a Rune feature change does
not silently drop the notice.

- **Copyright:** Copyright © 2017 IBM Corp. with Reserved Font Name "Plex"
- **License:** SIL Open Font License, Version 1.1 — full text in Appendix D.
- Upstream notice: `crates/rune/assets/IBMPlexMono-LICENSE.txt` in Rune.

#### Chromium Windows cursor bitmaps

Rune derives 18 PNG cursor images from Chromium's Windows cursor resources
(`ui/resources/cursors/*.cur`), covering `Cursor::Cell`, middle-click
autoscroll pan cursors, grab/grabbing, zoom in/out, alias, and copy cursors.
These are covered by Chromium's root BSD 3-Clause License.

- **Copyright:** Copyright 2015 The Chromium Authors
- **License:** BSD 3-Clause — full text in Appendix C.
- Upstream notice: section 3 of Rune's `THIRD_PARTY_NOTICES.md`.

#### Minimal Win32 FFI bindings (`rune-win32`)

Rune's `crates/rune-win32` derives Win32 FFI declarations, layouts, and
constants from Microsoft's `windows-rs` workspace:

- **`windows-sys` 0.61.2** — MIT License (dual-licensed MIT OR Apache-2.0;
  used under MIT)
- **`windows-link` 0.2.1** — MIT License (dual-licensed MIT OR Apache-2.0;
  used under MIT)
- **Copyright:** Copyright (c) Microsoft Corporation. MIT text in Appendix A.
- Upstream notice: `crates/rune-win32/LICENSE-MIT` in Rune.

#### Accessibility bridge (`rune-a11y`)

`rune-a11y` reports derivation from or adaptation of these projects in
`crates/rune-a11y/THIRD_PARTY_NOTICES.md`:

- **AccessKit** (`accesskit`, `accesskit_consumer`, `accesskit_macos`,
  `accesskit_windows`, `accesskit_atspi_common`, `accesskit_unix`,
  `accesskit_android`) — Copyright 2022–2026 The AccessKit Authors.
  Licensed under the Apache License 2.0 or the MIT License, at your option.
  <https://github.com/AccessKit/accesskit>
- **Chromium** (accessibility role/attribute abstractions derived via
  AccessKit) — Copyright 2018 The Chromium Authors. BSD-style license.
  <https://chromium.googlesource.com/chromium/src>
- **kurbo** (2D geometry primitives) — Copyright 2018 The kurbo Authors.
  Licensed under the Apache License 2.0 or the MIT License, at your option.
  <https://github.com/linebender/kurbo>

#### Optional Rune components not in this build

Rune's notice file also covers optional components such as KaTeX math fonts,
the RaTeX math WASM typesetter, and bundled grammars under features that
are not enabled here. None of those packages appear in this repository's
lockfiles. If you enable those Rune features, consult Rune's
`THIRD_PARTY_NOTICES.md` and ship the corresponding notices.

---

## 2. Icons — Lucide, Feather, and Cole Bemis

`src/icons.rs` contains inline stroke SVGs described in the source as
Lucide geometry at 1.75 stroke width. Lucide's lineage includes icons from
Feather by Cole Bemis. The LUMON "B3 Beacon" mark in the same file is an
original project brand asset, not a third-party icon, and is documented in
[`ASSETS.md`](ASSETS.md).

- **Lucide** (<https://lucide.dev/>, <https://github.com/lucide-icons/lucide>)
  — ISC License, Copyright (c) 2026 Lucide Icons and Contributors. Current
  Lucide licensing also makes portions available under the MIT License,
  Copyright (c) 2013-present Cole Bemis; earlier Lucide releases used
  "Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as
  part of Feather (MIT). All other copyright (c) for Lucide are held by
  Lucide Contributors 2022." Verify the exact Lucide version used if you
  need to rely on a specific wording. ISC text in Appendix B; MIT text in
  Appendix A.
- **Feather** (<https://feathericons.com/>,
  <https://github.com/feathericons/feather>) — MIT License, Copyright (c)
  2013-2023 Cole Bemis. MIT text in Appendix A.
- No Lucide or Feather trademark rights are granted; names are used for
  attribution only.

---

## 3. Maps, tiles, and geocoding

Map layers and geocoding use external services at runtime. No Esri, HERE, or
Garmin map data is bundled in this repository. The bundled
`assets/photos/map-limon.webp` is a static raster rendered from
OpenStreetMap tiles; see below.

### 3.1 OpenStreetMap

- **Data:** © OpenStreetMap contributors.
- **License:** Open Database License (ODbL) 1.0 —
  <https://opendatacommons.org/licenses/odbl/1-0/>. Full text is not
  reproduced here; fetch it from Open Data Commons.
- **Copyright page:** <https://www.openstreetmap.org/copyright>
- **Attribution:** The required credit is **"© OpenStreetMap contributors"**.
  The app displays it on map surfaces (the `MapLayer::attribution()` string
  in `src/map_tiles.rs`, the map attribution row in `src/location.rs` and
  `src/agency.rs`, and the Datos card in `src/settings.rs`). It must remain
  visible wherever OpenStreetMap-derived maps appear.
- **Bundled static map:** `assets/photos/map-limon.webp` is an OSM-derived
  raster used as the offline/headless fallback. It is not claimed as a
  project-owned asset; keep the OpenStreetMap attribution when it is shown.
  Its tile source, capture date, zoom levels, and provider terms should be
  documented and confirmed before public redistribution (see
  [`ASSETS.md`](ASSETS.md)).
- **Standard tile layer:** `MapLayer::Standard` fetches
  `https://tile.openstreetmap.org/{z}/{x}/{y}.png` at runtime with the
  identifying `User-Agent: lumon-desktop/0.2 (https://github.com/otnel/lumon-desktop)`.
  Use is subject to the OpenStreetMap Foundation **Tile Usage Policy**
  (<https://operations.osmfoundation.org/policies/tiles/>). This is a
  community-funded service with no SLA; verify compliance for on-disk tile
  caching (`map-cache`), request volume, and any public distribution. For
  production or high-volume use, configure an approved tile provider or
  self-host tiles.
- OSM data is also available under ODbL; attribution to OpenStreetMap
  contributors does not imply endorsement by the OpenStreetMap Foundation.

### 3.2 Esri ArcGIS Online basemaps (Minimal, Dark, Streets)

`src/map_tiles.rs` uses three keyless ArcGIS Online raster services from
`server.arcgisonline.com`:

- `Canvas/World_Light_Gray_Base` (`Minimal`)
- `Canvas/World_Dark_Gray_Base` (`Dark`)
- `World_Street_Map` (`Streets`)

**In-app attribution strings (checked against each service's
`copyrightText` metadata on 2026-12-25):**

- Minimal / Dark (`World_Light_Gray_Base`, `World_Dark_Gray_Base`):
  `Esri, HERE, Garmin, © OpenStreetMap contributors, and the GIS user community`
- Streets (`World_Street_Map`): `Sources: Esri, HERE, Garmin, USGS, Intermap, INCREMENT P, NRCan, Esri Japan, METI, Esri China (Hong Kong), Esri Korea, Esri (Thailand), NGCC, © OpenStreetMap contributors, and the GIS User Community`
- Standard (`tile.openstreetmap.org`): `© OpenStreetMap contributors`

If a provider changes its metadata, update `MapLayer::attribution()` to match.

- **Esri terms:** Esri products and services are subject to Esri's
  agreement, including the Esri Master Agreement /
  Terms of Use (<https://www.esri.com/en-us/legal/terms/full-master-agreement>)
  and applicable ArcGIS Online terms. Keyless access to ArcGIS Online tile
  services may not be licensed for production or commercial use without an
  ArcGIS account or API key; confirm this before public release.
- **HERE and Garmin:** these names appear in the Esri basemap attribution
  as data sources. HERE and Garmin are trademarks of their respective
  owners; their data is provided through Esri and is not bundled here.
- No Esri, HERE, or Garmin endorsement is implied.

### 3.3 Nominatim

Address and place geocoding uses the OpenStreetMap Foundation's public
Nominatim instance at `https://nominatim.openstreetmap.org/search` (country
filter `cr`, limit 1) and sends the identifying User-Agent
`lumon-desktop/0.2 (https://github.com/otnel/lumon-desktop)`.

- **Usage policy:** Nominatim Usage Policy —
  <https://operations.osmfoundation.org/policies/nominatim/>. The public
  instance requires an identifying User-Agent or Referer, limits requests
  (generally 1 request/second maximum), prohibits autocomplete, requires
  caching where appropriate, and is provided without warranty or SLA.
- **Results:** Nominatim results are derived from OpenStreetMap data and are
  subject to ODbL and "© OpenStreetMap contributors" attribution.
- **Verification caveat:** the app calls Nominatim only on explicit user
  action with a single request, but it does not implement an explicit
  client-side rate limiter or result cache. Verify compliance with the
  current policy before public release and consider a self-hosted or
  commercial geocoder for production use.

---

## 4. OpenTunnel

`fleet/crates/fleet-transport` uses the Rust crate **`opentunnel` 0.6.2**
(MIT License) as an optional blind-TLS tunnel transport provider for the
Fleet Node (`FLEET_TRANSPORT=opentunnel` or `direct`; a standalone Fleet Node
defaults to `direct`, while the desktop one-click managed node defaults to
OpenTunnel).

- **Repository:** <https://github.com/anomalyco/opentunnel>
- **License:** MIT.
- **Copyright:** Copyright (c) 2026 opentunnel, per the upstream `LICENSE` at
  <https://github.com/anomalyco/opentunnel>. Include the upstream license file
  verbatim in any release notice bundle.
- The OpenTunnel **relay service**, if used, is a separate service subject
  to its own terms. No relay credentials, endpoints, or data are bundled in
  this repository.

---

## 5. Cryptography, TLS, and certificates

### 5.1 ring

**`ring` 0.17.14** — license declared as `Apache-2.0 AND ISC`
(<https://github.com/briansmith/ring>).

- **ISC portions:** Copyright 2015-2025 Brian Smith — ISC text in Appendix B.
- **BoringSSL-derived portions:** Apache License 2.0 — full text at
  <https://www.apache.org/licenses/LICENSE-2.0> (ring ships it as
  `LICENSE-BoringSSL`; see also
  <https://boringssl.googlesource.com/boringssl/>).
- **once_cell polyfill:** `ring` includes code in `src/polyfill/once_cell`
  from the **once_cell** project under Apache-2.0 OR MIT (once_cell 1.21.4
  also appears as a separate crate in the root lockfile under MIT OR Apache-2.0).
  Links: <https://github.com/matklad/once_cell>,
  <https://www.apache.org/licenses/LICENSE-2.0>.
- `ring` also carries `LICENSE-other-bits` with additional ISC notices;
  consult the crate archive for all file-level notices.

### 5.2 rustls and webpki

- **rustls 0.23.49**, **rustls-native-certs 0.8.5**, **hyper-rustls 0.27.11**
  — `Apache-2.0 OR ISC OR MIT` (crate metadata). This project uses them
  under those terms; full texts in Appendices A/B and
  <https://www.apache.org/licenses/LICENSE-2.0>.
- **rustls-webpki 0.103.17**, **untrusted 0.9.0** — ISC (Appendix B; exact
  copyright in each crate).
- **rustls-pki-types 1.16.0**, **rustls-platform-verifier 0.7.1** —
  `MIT OR Apache-2.0`.
- **webpki-root-certs 1.0.12** — `CDLA-Permissive-2.0`
  (<https://github.com/rustls/webpki-roots>). This crate carries the Mozilla
  root certificate store; full agreement reproduced in Appendix E.

### 5.3 Other crypto crates

- **subtle 2.6.1** — BSD-3-Clause (constant-time helper crate by
  dalek-cryptography; exact copyright in the crate package).
- **zeroize 1.9.2** — Apache-2.0 OR MIT.
- **rcgen 0.14.12**, **x509-parser 0.18.1**, **asn1-rs 0.7.2**,
  **der-parser 10.0.0**, **oid-registry 0.8.1**, **pem 4.0.1**,
  **yasna 0.6.0**, **const-oid 0.10.3**, **rusticata-macros 4.1.0** —
  MIT OR Apache-2.0 / MIT/Apache-2.0 (crate metadata).
- **base64 0.22.1/0.23.1**, **data-encoding 2.11.1**, **sha1 0.10.7/0.11.0**,
  **digest 0.10.7/0.11.3**, **crypto-common 0.1.7/0.2.2**,
  **block-buffer 0.10.4/0.12.3**, **generic-array 0.14.7**,
  **typenum 1.20.1**, **hybrid-array 0.4.16**, **cpufeatures 0.2.17/0.3.2** —
  MIT OR Apache-2.0.
- **rand 0.9.5/0.10.5**, **rand_chacha 0.9.0**, **rand_core 0.9.5/0.10.1**,
  **getrandom 0.2.17/0.3.4/0.4.4**, **ppv-lite86 0.2.21**,
  **chacha20 0.10.2** — MIT OR Apache-2.0.
- **r-efi 5.3.0/7.2.0** — MIT OR Apache-2.0 OR LGPL-2.1-or-later; this
  project relies on the MIT/Apache options.

---

## 6. SQLite and storage

- **SQLite** — public domain. SQLite is embedded through
  `libsqlite3-sys`'s `bundled-sqlcipher-vendored-openssl` feature. Copyright
  page: <https://www.sqlite.org/copyright.html>. SQLite is not open-source
  licensed; it is dedicated to the public domain.
- **SQLCipher** — BSD-3-Clause-style license (Copyright (c) 2008-2012 Zetetic
  LLC). Bundled and compiled by `libsqlite3-sys` for opt-in Fleet Node
  database encryption through **sqlcipher-src 421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2**
  (crate license metadata: MIT AND BSD-3-Clause AND blessing AND WTFPL;
  includes SQLCipher, SQLite and LibTomCrypt sources). License:
  <https://www.zetetic.net/sqlcipher/license/>. The vendored build uses the
  OpenSSL crypto provider below.
- **OpenSSL 3.6.3** (via **openssl-sys 0.9.116** and **openssl-src
  300.6.1+3.6.3**, MIT/Apache-2.0) — Apache-2.0 License, Copyright the OpenSSL
  Project. Vendored build dependency of SQLCipher:
  <https://www.openssl.org/source/license.html>.
- **rusqlite 0.44.0** and **libsqlite3-sys 0.41.0** — MIT License,
  Copyright (c) 2014 The rusqlite developers
  (<https://github.com/rusqlite/rusqlite>). MIT text in Appendix A.
- **sqlite-wasm-rs 0.7.1** and **rsqlite-vfs 0.2.0** - MIT (crate
  metadata); present in the root lockfile as target/optional support
  crates.
- **hashlink 0.12.3**, **fallible-iterator 0.3.0**,
  **fallible-streaming-iterator 0.1.9**, **hashbrown 0.17.2**,
  **smallvec 1.16.7**, **bitflags 2.13.2**, **vcpkg 0.2.15**,
  **pkg-config 0.3.34**, **shlex 2.0.1**, **cc 1.15.0**,
  **find-msvc-tools 0.1.18** — MIT OR Apache-2.0 / MIT/Apache-2.0 (crate
  metadata).
- **foldhash 0.2.0** — Zlib.

---

## 7. Rust crate ecosystem

Versions in the root `Cargo.lock` were reviewed with `cargo metadata`
on 2026-12-25. Every crate in that file is third-party software under its
own license. The families below cover the direct dependencies and the
transitive graph; exact copyright lines and full texts live in each crate
archive (usually `LICENSE*` in the package).

### 7.1 Direct dependencies

- **Desktop (`Cargo.toml` → root lock):** Rune (git pinned rev, above),
  reqwest 0.13.5, rustls 0.23.49, ring 0.17.14, serde 1.0.230,
  serde_json 1.0.157, fleet-protocol 0.2.0 (this repository),
  tungstenite 0.29.0, windows 0.62.2, windows-future 0.3.2,
  embed-resource 3.0.12.
- **Fleet crates (root `Cargo.toml` workspace → root lock):** axum 0.8.9,
  tokio 1.55.0, tokio-tungstenite 0.29.0 (dev), tower 0.5.3 (dev),
  tower-http 0.6.11, serde 1.0.230, serde_json 1.0.157, rusqlite 0.44.0,
  zeroize 1.9.2, sqlcipher-src 421.0.0 (SQLCipher 4.21.0),
  openssl-sys 0.9.116, openssl-src 300.6.1+3.6.3 (build),
  ring 0.17.14, base64 0.22.1, qrcode 0.15.0, url 2.5.9, tracing 0.1.45,
  tracing-subscriber 0.3.24, reqwest 0.13.5, rustls 0.23.49,
  futures-util 0.3.34, opentunnel 0.6.2.

### 7.2 Families present in the root lockfile

| Family | Representative crates | Declared license(s) upstream |
|---|---|---|
| Async runtime, HTTP, WebSocket | tokio, tokio-macros, tokio-util, tokio-rustls, tokio-tungstenite, axum, axum-core, tower, tower-http, tower-layer, tower-service, hyper, hyper-util, hyper-rustls, h2, http, http-body, http-body-util, httparse, httpdate, mio, socket2, bytes, futures-*, want, try-lock, tungstenite, matchit | MIT (tokio, axum, tower, hyper, h2, http-body*, bytes); MIT OR Apache-2.0 (http, httparse, httpdate, socket2, futures-*, tungstenite, pin-project-lite, want, try-lock); Apache-2.0 OR ISC OR MIT (hyper-rustls, tokio-rustls); MIT AND BSD-3-Clause (matchit) |
| Serialization, parsing, macros | serde, serde_core, serde_derive, serde_json, serde_path_to_error, serde_urlencoded, toml, toml_datetime, toml_parser, toml_writer, serde_spanned, semver, syn, quote, proc-macro2, thiserror, thiserror-impl, synstructure, rustc_version, version_check, autocfg, winnow, nom, minimal-lexical, unicode-ident, zmij, itoa, ryu, memchr, aho-corasick | Mostly MIT OR Apache-2.0; MIT for some (generic-array, winnow, zmij); Unlicense OR MIT (memchr, aho-corasick); Apache-2.0 OR BSL-1.0 (ryu); MIT/Apache-2.0 (version_check); (MIT OR Apache-2.0) AND Unicode-3.0 (unicode-ident) |
| TLS, crypto, certificates | ring, rustls, rustls-webpki, rustls-pki-types, rustls-native-certs, rustls-platform-verifier, webpki-root-certs, subtle, untrusted, zeroize, base64, data-encoding, sha1, digest, crypto-common, block-buffer, generic-array, typenum, hybrid-array, cpufeatures, rand, rand_chacha, rand_core, getrandom, ppv-lite86, chacha20, rcgen, x509-parser, asn1-rs, der-parser, oid-registry, pem, yasna, const-oid, rusticata-macros, r-efi | ring Apache-2.0 AND ISC; rustls family Apache-2.0 OR ISC OR MIT; rustls-webpki/untrusted ISC; subtle BSD-3-Clause; webpki-root-certs CDLA-Permissive-2.0; r-efi MIT OR Apache-2.0 OR LGPL-2.1-or-later; most others MIT OR Apache-2.0 or Apache-2.0 OR MIT |
| SQLite and storage | rusqlite, libsqlite3-sys, fallible-iterator, fallible-streaming-iterator, hashbrown, rsqlite-vfs, sqlite-wasm-rs, smallvec, bitflags, vcpkg, pkg-config, shlex, cc, find-msvc-tools, sqlcipher-src, openssl-sys, openssl-src | rusqlite/libsqlite3-sys/rsqlite-vfs/sqlite-wasm-rs MIT; SQLite public domain; SQLCipher BSD-3-Clause-style; sqlcipher-src MIT AND BSD-3-Clause AND blessing AND WTFPL; OpenSSL Apache-2.0; openssl-sys/openssl-src MIT OR Apache-2.0; hashbrown/smallvec/bitflags MIT OR Apache-2.0; vcpkg MIT/Apache-2.0 |
| Observability, time, utilities | tracing, tracing-attributes, tracing-core, tracing-log, tracing-subscriber, matchers, regex-automata, regex-syntax, sharded-slab, thread_local, nu-ansi-term, valuable, log, lazy_static, humantime, time, time-core, time-macros, deranged, num-conv, powerfmt, fnv, sync_wrapper, slab, indexmap, equivalent, bit-vec, qrcode, embed-resource, winreg, vswhom, vswhom-sys | Mostly MIT OR Apache-2.0; valuable MIT; fnv Apache-2.0/MIT; sync_wrapper Apache-2.0; qrcode MIT OR Apache-2.0; embed-resource/winreg/vswhom/vswhom-sys MIT; bit-vec Apache-2.0 OR MIT; lazy_static/humantime/time family MIT OR Apache-2.0 |
| Unicode and internationalization | ICU4X 2.4.0 family (icu_collections, icu_locale_core, icu_normalizer, icu_normalizer_data, icu_properties, icu_properties_data, icu_provider, litemap, potential_utf, tinystr, writeable, yoke, yoke-derive, zerofrom, zerofrom-derive, zerotrie, zerovec, zerovec-derive), unicode-ident, idna, idna_adapter, url, form_urlencoded, percent-encoding, utf8_iter, utf_types, simdutf8, simd_cesu8 | Unicode-3.0 (ICU4X family); unicode-ident (MIT OR Apache-2.0) AND Unicode-3.0; idna/url/etc. MIT OR Apache-2.0 or Apache-2.0 OR MIT |
| Windows platform | windows 0.62.2, windows-core 0.62.2, windows-future 0.3.2, windows-sys 0.52.0/0.61.2, windows-targets 0.52.6, windows_* target crates, windows-link, windows-collections, windows-implement, windows-interface, windows-numerics, windows-result, windows-strings, windows-threading, schannel 0.1.31 | windows-rs crates MIT OR Apache-2.0; schannel MIT; note Rune's own derived windows-sys/windows-link bindings are separately MIT (© Microsoft Corporation) |
| Cross-platform, WASM, mobile plumbing (conditional) | core-foundation, core-foundation-sys, security-framework, security-framework-sys, jni, jni-macros, jni-sys, jni-sys-macros, android_system_properties, wasm-bindgen, wasm-bindgen-futures, wasm-bindgen-macro, wasm-bindgen-macro-support, wasm-bindgen-shared, js-sys, web-sys, wasi, wasip2, wit-bindgen, raw-window-handle, bytemuck, zerocopy, zerocopy-derive | MIT OR Apache-2.0; Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT (wasi, wasip2, wit-bindgen); raw-window-handle MIT OR Apache-2.0 OR Zlib; bytemuck Zlib OR Apache-2.0 OR MIT; zerocopy BSD-2-Clause OR Apache-2.0 OR MIT |
| Build and miscellaneous | embed-resource, cc, pkg-config, vcpkg, winreg, vswhom, vswhom-sys, shlex, find-msvc-tools, rustc_version, semver, autocfg, version_check, bytemuck, raw-window-handle, zerocopy, memchr, aho-corasick, fnv, foldhash, bit-vec, matchit, ryu, sync_wrapper | Mixed MIT, MIT OR Apache-2.0, Apache-2.0, ISC/BSD where noted; see each package |

Conditional target crates (Apple, Android, WASM, Linux) appear in the
lockfiles because of Cargo's target-aware resolution; they are not all
compiled into the Windows release. The same rules apply if they are built.

### 7.3 Other licenses referenced by crate metadata

- **Apache-2.0** — <https://www.apache.org/licenses/LICENSE-2.0>
- **Zlib** — <https://opensource.org/license/zlib>
- **BSL-1.0** — <https://opensource.org/license/bsl-1-0>
- **Unlicense** — <https://unlicense.org/>
- **LGPL-2.1-or-later** (alternative option for `r-efi`) —
  <https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html>
- **BSD-2-Clause** — <https://opensource.org/license/bsd-2-clause>

Full license texts for those crates should be taken from the crate archives
or the links above when assembling a release notice bundle.

---

## 8. Project brand and removed legacy assets

The B3 Beacon mark in `src/icons.rs` and the app icons, favicons, touch icon,
and adaptive icon layers in `assets/icons/*` are original LUMON Desktop
project brand assets (project materials), not third-party components; no
registered-trademark claim is made. They are documented in
[`ASSETS.md`](ASSETS.md) and
[`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).

Removed historical catalog photo sets, the legacy bundled hero photograph,
`assets/media/*` captures, and the catalog generator remain in older git
commits only and are not re-imported without documented rights. Production
builds fetch catalog data and marketplace media from the LUMON API at runtime
and ship no bundled marketplace records; those remote images belong to their
uploaders or the service operator.

`assets/photos/map-limon.webp` is an OpenStreetMap-derived raster and is
covered under section 3.1.

---

## Appendix A — MIT License

The MIT License text below applies to the components whose copyright notices
are listed after it, and to other MIT-licensed crates identified in their
own packages. The project's own `LICENSE` is the MIT License for Otnel's
Project Materials, as qualified by `NOTICE.md`; it is not a third-party
notice.

```text
MIT License

Copyright notices:
  - Rune framework and Rune workspace crates: Copyright (c) 2026 Anomaly
  - Rune-derived windows-sys / windows-link bindings (crates/rune-win32):
    Copyright (c) Microsoft Corporation
  - Feather icons: Copyright (c) 2013-2023 Cole Bemis
    (Lucide's LICENSE also lists MIT copyright (c) 2013-present Cole Bemis
    for the icons listed there)
  - rusqlite and libsqlite3-sys: Copyright (c) 2014 The rusqlite developers
  - OpenTunnel crate (opentunnel 0.6.2): Copyright (c) 2026 opentunnel
  - Other MIT-licensed crates listed in the lockfiles: copyright notices
    are in their respective crate packages

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Appendix B — ISC License

```text
ISC License

Copyright notices:
  - ring: Copyright 2015-2025 Brian Smith
  - Lucide: Copyright (c) 2026 Lucide Icons and Contributors
  - rustls-webpki and untrusted: copyright notices in their crate packages

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY
SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION
OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN
CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

Older Lucide versions used the wording: "Copyright (c) for portions of
Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT). All other
copyright (c) for Lucide are held by Lucide Contributors 2022." The ISC
permission text is the same.

## Appendix C — BSD 3-Clause License

### Chromium Windows cursor bitmaps

```text
Copyright 2015 The Chromium Authors

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google LLC nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### rune-svg path stroker

`rune-svg` carries a BSD-3-Clause file with these copyright lines:

```text
Copyright (c) 2006 The Android Open Source Project. All rights reserved.
Copyright (c) 2008 The Android Open Source Project. All rights reserved.
Copyright (c) 2011 Google Inc. All rights reserved.
Copyright (c) 2014 Google Inc. All rights reserved.
Copyright (c) 2020 Yevhenii Reizner. All rights reserved.
```

The full BSD-3-Clause text is in Rune's
`crates/rune-svg/LICENSE-BSD-3-CLAUSE` at the pinned revision; it uses the
standard three-clause terms with "Neither the name of the copyright holder
nor the names of its contributors ..." in clause 3. Fetch the upstream file
for a verbatim copy.

## Appendix D — SIL Open Font License 1.1

Applies to **Inter** (Copyright (c) 2016 The Inter Project Authors) and,
conditionally for browser WASM builds, **IBM Plex Mono** (Copyright © 2017
IBM Corp. with Reserved Font Name "Plex").

```text
Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION AND CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

For IBM Plex Mono, add the notice:
`Copyright © 2017 IBM Corp. with Reserved Font Name "Plex"`.

## Appendix E — CDLA-Permissive-2.0 (webpki-root-certs)

```text
# Community Data License Agreement - Permissive - Version 2.0

This is the Community Data License Agreement - Permissive, Version
2.0 (the "agreement"). Data Provider(s) and Data Recipient(s) agree
as follows:

## 1. Provision of the Data

1.1. A Data Recipient may use, modify, and share the Data made
available by Data Provider(s) under this agreement if that Data
Recipient follows the terms of this agreement.

1.2. This agreement does not impose any restriction on a Data
Recipient's use, modification, or sharing of any portions of the
Data that are in the public domain or that may be used, modified,
or shared under any other legal exception or limitation.

## 2. Conditions for Sharing Data

2.1. A Data Recipient may share Data, with or without modifications, so
long as the Data Recipient makes available the text of this agreement
with the shared Data.

## 3. No Restrictions on Results

3.1. This agreement does not impose any restriction or obligations
with respect to the use, modification, or sharing of Results.

## 4. No Warranty; Limitation of Liability

4.1. All Data Recipients receive the Data subject to the following
terms:

THE DATA IS PROVIDED ON AN "AS IS" BASIS, WITHOUT REPRESENTATIONS,
WARRANTIES OR CONDITIONS OF ANY KIND, EITHER EXPRESS OR IMPLIED
INCLUDING, WITHOUT LIMITATION, ANY WARRANTIES OR CONDITIONS OF TITLE,
NON-INFRINGEMENT, MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.

NO DATA PROVIDER SHALL HAVE ANY LIABILITY FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING
WITHOUT LIMITATION LOST PROFITS), HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE DATA OR RESULTS,
EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.

## 5. Definitions

5.1. "Data" means the material received by a Data Recipient under
this agreement.

5.2. "Data Provider" means any person who is the source of Data
provided under this agreement and in reliance on a Data Recipient's
agreement to its terms.

5.3. "Data Recipient" means any person who receives Data directly
or indirectly from a Data Provider and agrees to the terms of this
agreement.

5.4. "Results" means any outcome obtained by computational analysis
of Data, including for example machine learning models and models'
insights.
```

## Appendix F — Unicode License V3 (Unicode-3.0)

Applies to the ICU4X 2.4.0 family and to `unicode-ident`'s Unicode-3.0
component.

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 2020-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.

SPDX-License-Identifier: Unicode-3.0

—

Portions of ICU4X may have been adapted from ICU4C and/or ICU4J.
ICU 1.8.1 to ICU 57.1 © 1995-2016 International Business Machines Corporation and others.
```

## Appendix G — Longer texts and external terms (links)

The following texts are longer than practical to reproduce here; fetch the
exact version from the linked source before shipping a public release:

- Apache License 2.0 (ring/BoringSSL portions, AccessKit, kurbo, many
  crates): <https://www.apache.org/licenses/LICENSE-2.0>
- Open Database License 1.0 (OpenStreetMap):
  <https://opendatacommons.org/licenses/odbl/1-0/>
- OpenStreetMap copyright and attribution:
  <https://www.openstreetmap.org/copyright>
- OpenStreetMap Tile Usage Policy:
  <https://operations.osmfoundation.org/policies/tiles/>
- Nominatim Usage Policy:
  <https://operations.osmfoundation.org/policies/nominatim/>
- Esri legal terms:
  <https://www.esri.com/en-us/legal/terms/full-master-agreement>
- OpenTunnel repository and license:
  <https://github.com/anomalyco/opentunnel>
- Rune repository, license, and third-party notices (pinned revision):
  <https://github.com/anomalyco/rune/tree/705c95710c6ed650dcb5888081542f3efbd27a1e>
- SQLite copyright: <https://www.sqlite.org/copyright.html>
- SQLCipher license: <https://www.zetetic.net/sqlcipher/license/>
- OpenSSL license: <https://www.openssl.org/source/license.html>
- Zlib, BSL-1.0, BSD-2-Clause, Unlicense, LGPL-2.1:
  <https://opensource.org/license/zlib>,
  <https://opensource.org/license/bsl-1-0>,
  <https://opensource.org/license/bsd-2-clause>,
  <https://unlicense.org/>,
  <https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html>

---

## Maintaining this file

When dependencies, the Rune pin, map providers, or bundled assets change,
update this file together with [`docs/LICENSING.md`](docs/LICENSING.md).
Before each public release, re-run the notice checklist in
[`docs/LICENSING.md`](docs/LICENSING.md) and confirm that project brand,
runtime-media and map attributions remain accurate and that no removed legacy
asset has been re-imported.
