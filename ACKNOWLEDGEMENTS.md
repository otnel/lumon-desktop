# Acknowledgements

LUMON Desktop exists because of the work of many people and projects. Thank
you to everyone who builds, maintains, documents, and shares the tools below.

This page is a human-readable thank-you. The binding license terms and
required notices are in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and
the upstream licenses they reference. LUMON Desktop itself is
source-available under [`LICENSE`](LICENSE) and [`NOTICE.md`](NOTICE.md), not
open-source software; these acknowledgements do not change any license.

## UI framework, typography, and icons

- **Rune and Anomaly** — thank you for Rune, a GPU-rendered Rust UI framework
  with no webview and no JavaScript runtime, and for sharing it publicly.
  LUMON Desktop is built on Rune at commit
  `705c95710c6ed650dcb5888081542f3efbd27a1e`
  ([github.com/anomalyco/rune](https://github.com/anomalyco/rune)).
- **Anomaly and the OpenMono contributors** - thank you for the OpenMono
  typeface, the monospace family that sets LUMON Desktop by default under the
  SIL Open Font License 1.1 (bundled in `assets/fonts/`, with its license text)
  ([github.com/anomalyco/openmono](https://github.com/anomalyco/openmono)).
- **The Space Grotesk Project Authors** - thank you for the Space Grotesk
  display typeface that sets the landing wordmark under the SIL Open Font
  License 1.1 (bundled in `assets/fonts/`, with its license text)
  ([github.com/floriankarsten/space-grotesk](https://github.com/floriankarsten/space-grotesk)).
- **The Inter Project Authors** - thank you for the Inter typeface bundled
  inside Rune under the SIL Open Font License 1.1
  ([github.com/rsms/inter](https://github.com/rsms/inter)).
- **Lucide, Feather, and Cole Bemis** — thank you for the stroke icon
  geometry in the inline icon set in `src/icons.rs`
  ([lucide.dev](https://lucide.dev/),
  [feathericons.com](https://feathericons.com/)). Lucide is distributed
  under the ISC License with MIT-licensed portions; Feather is distributed
  under the MIT License.
- **The Rust project and the crates.io community** — thank you for the
  language, toolchain, and the libraries that make a native desktop app
  practical.

## Maps and places

- **OpenStreetMap contributors** — thank you for mapping the world. Map data
  is © OpenStreetMap contributors and available under the Open Database
  License 1.0 ([osm.org/copyright](https://www.openstreetmap.org/copyright)).
  The OpenStreetMap standard map layer and the static Limón map raster in
  the app depend on that work.
- **Esri, HERE, and Garmin** — thank you for the cartographic data and
  basemap tiles behind the Esri ArcGIS Online layers used for the Minimal,
  Dark, and Streets map styles; the app displays their attribution together
  with OpenStreetMap contributors. No Esri, HERE, or Garmin endorsement is
  implied.
- **Nominatim and the OpenStreetMap Foundation** — thank you for the
  OpenStreetMap geocoding service used for address and place lookup
  ([nominatim.org](https://nominatim.org/)).

## Fleet networking and security

- **OpenTunnel and Anomaly** — thank you for the OpenTunnel blind-TLS tunnel
  client crate (`opentunnel`), which lets a self-hosted Fleet Node expose a
  public endpoint without a public IP
  ([github.com/anomalyco/opentunnel](https://github.com/anomalyco/opentunnel)).
- **ring, BoringSSL, and once_cell** — thank you to Brian Smith and the ring
  contributors, and to the BoringSSL and once_cell authors, for the
  cryptography and TLS foundations used by the desktop app and Fleet Node
  ([github.com/briansmith/ring](https://github.com/briansmith/ring),
  [boringssl.googlesource.com/boringssl](https://boringssl.googlesource.com/boringssl/)).
- **The rustls, webpki, and webpki-root-certs maintainers** — thank you for
  the Rust TLS stack and the Mozilla root certificate store it relies on.
- **SQLite, SQLCipher and the rusqlite maintainers** — thank you for SQLite,
  placed in the public domain, SQLCipher for opt-in database encryption, and
  `rusqlite` and `libsqlite3-sys`, which bring them to Rust
  ([sqlite.org](https://www.sqlite.org/),
  [zetetic.net/sqlcipher](https://www.zetetic.net/sqlcipher/),
  [github.com/rusqlite/rusqlite](https://github.com/rusqlite/rusqlite)).
- **The OpenSSL Project** — thank you for OpenSSL, used as the vendored crypto
  provider for SQLCipher ([openssl.org](https://www.openssl.org/)).
- **Tokio, Axum, Tower, Hyper, and the async Rust community** — thank you for
  the runtime, HTTP, and WebSocket building blocks used by Fleet Node and the
  desktop networking layer
  ([tokio.rs](https://tokio.rs/),
  [github.com/tokio-rs/axum](https://github.com/tokio-rs/axum)).

## The wider crate ecosystem

Thank you to the authors and maintainers of all the crates that appear in
the root `Cargo.lock`: serde and serde_json, reqwest,
tungstenite and tokio-tungstenite, qrcode, URL and IDNA, ICU4X and Unicode
data, the `windows-rs` family, `embed-resource`, tracing, TLS and certificate
crates, and the many small utility crates that hold everything together. Their work is credited in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)
and in each package's own license files.

## What is not listed here

The B3 Beacon mark, the app icons and other original LUMON Desktop brand
assets are **project materials**, not third-party components, so they are
documented in [`ASSETS.md`](ASSETS.md) and
[`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md) rather than credited
here. Removed legacy catalog photos, the old bundled hero photograph, and
`assets/media/*` captures remain in older git history and are not re-imported
without documented rights. Runtime marketplace media is fetched from the
LUMON API and belongs to its uploaders or operator; no third-party credit is
invented for it.

If you believe a project or person is missing from this page, please open an
issue so we can correct it.
