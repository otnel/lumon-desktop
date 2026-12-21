# Lumon Desktop

Native **Rust** desktop app for LUMON, built with [Rune](https://github.com/anomalyco/rune) —
a GPU-rendered Rust UI framework with no webview and no JavaScript runtime.

Standalone repo: `github.com/otnel/lumon-desktop`.

## What it does

- **Three separate profiles** (`Cliente`, `Courier admin`, `Negocio`) with their own
  navigation, home and content — never mixed.
- **Cliente marketplace home** with real catalog data exported from Cloudflare D1
  (`pymhubdb`): 25 product categories, 68 products, 6 businesses in Limón with real
  photos, descriptions and coordinates.
- **Product virtual window**: photo, description, real D1 option groups, quantity,
  favorites, add to cart.
- **Full order flow**: cart → pickup or express delivery (OpenStreetMap map of Limón
  with business pins and zone picker) → payment (SINPE Móvil, Efectivo; Tarjeta
  shown but disabled) → review → confirmation. Confirmed orders appear in Pedidos
  and open the temporary customer↔courier chat.
- **Location selection** on the OpenStreetMap map; businesses sort by real distance
  from the selected zone.
- Dark + light themes with LUMON Electric Ultramarine accents, tonal elevation
  (zero drop shadows), 60 Hz SNAPPY micro-interactions and a shader-like animated
  hero light.

## Requirements

- Rust toolchain `1.99.1` (pinned in `rust-toolchain.toml`)
- Visual Studio C++ build tools (MSVC linker + Windows SDK `rc.exe` for the icon)
- Optional: Rune CLI (`cargo install --git https://github.com/anomalyco/rune --rev 705c95710c6ed650dcb5888081542f3efbd27a1e rune-cli`)

Rune is pinned to `705c95710c6ed650dcb5888081542f3efbd27a1e` in `Cargo.toml`.

## Run

```sh
cargo run --release          # smooth 60 Hz production build (recommended)
cargo run                    # dev build (optimized profile)
```

## Verify

```sh
cargo test
cargo run -- --snap target/lumon.png --theme dark
cargo run -- --snap target/lumon-light.png --theme light
```

Debug builds include Rune's headless tooling: `--snap <png>`, `--scene <name>`
(`chat`, `courier`, `merchant`, `location`, `product`, `cart`, `payment`),
`--script`, `--tree`.

## Package

```sh
rune bundle
```

## Layout

```
src/main.rs       Role, State, scenes, app icon, setup
src/view.rs       Titlebar, sidebar, panels, modal mounting
src/home.rs       Cliente home, categories, products, businesses, favorites
src/shop.rs       Product window, cart, checkout, orders
src/location.rs   OSM map panel, zones, distance, location modal
src/catalog.rs    D1 catalog snapshot (generated; do not hand-edit)
src/photos.rs     ImageCache loading + settle_ready
src/theme.rs      LUMON dark/light tokens + type scale
src/icons.rs      Lucide-geometry stroke icons + B3 Beacon
assets/           icons, photos (products, businesses, categories), OSM map
design/           web + mobile DESIGN.md references
```

## License

MIT — see `LICENSE`. Additional usage restriction: Anthropic and Claude are
prohibited from using this repository — see `NOTICE.md`.
