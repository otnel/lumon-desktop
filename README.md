# Lumon Desktop

Native **Rust** desktop app for LUMON — a neighborhood marketplace — built with
[Rune](https://github.com/anomalyco/rune), a GPU-rendered Rust UI framework
with no webview and no JavaScript runtime.

Open-source repository: `github.com/otnel/lumon-desktop`.

## Demo

[![LUMON Desktop — Cliente home](assets/media/lumon-desktop.png)](https://github.com/otnel/lumon-desktop/releases/download/demo-2026-12-22/lumon-update-wave.mp4)

https://github.com/otnel/lumon-desktop/releases/download/demo-2026-12-22/lumon-update-wave.mp4

The clip shows the update prompt and the glass-lens restart sequence that
reveals the interface after accepting an update.

## Features

- **Three separate profiles** (`Cliente`, `Courier admin`, `Negocio`), each
  with its own navigation, home and content — never mixed.
- **Cliente marketplace home**: animated accent hero, search, OpenStreetMap
  location picker, categories derived from the catalog (only non-empty ones),
  "Para ti" picks derived from favorites and orders, sort controls, product
  grid with favorites and quick-add, distance-sorted businesses, Favoritos
  panel.
- **Explorar**: scale-ready discovery workspace with a collapsible filter
  column (hierarchical categories, searchable business selector, price and
  distance bands, sort), active-filter chips and incremental "Cargar más"
  pagination over the real catalog.
- **Information architecture (v0.2)**: compact bounded home sections with
  "Ver todos", global search with recent searches and accent-insensitive
  ranking, dedicated business storefronts, and a collapsible temporary chat
  panel. Catalog lookups, folded search and geo distances come from a shared
  `OnceLock` index.
- **Product virtual window**: bundled photo, description, real option groups
  (required/optional, price deltas), quantity, favorites, add to cart.
- **Order flow**: cart → pickup or express delivery (OpenStreetMap map of
  Limón with business pins and zone picker) → payment via SINPE Móvil or cash
  (card visible but disabled as "Próximamente") → review → confirmation.
  Confirmed orders appear in Pedidos with a status timeline, reorder and a
  tracking modal (status timeline, item summary, delivery and payment), and
  open the temporary customer↔courier chat with quick reply templates.
- **Notifications**: titlebar bell with unread count and a notice panel for
  orders, favorites and system messages.
- **First-run onboarding**: welcome overlay with a quick tour and theme /
  appearance choices, reopenable from Ajustes or the command palette.
- **Local preferences**: theme, appearance, zone, sort, business, favorites
  and onboarding state are saved locally under the user's config directory.
- **Negocio panel**: business selector, real KPIs, catalog and session orders.
- **Courier admin panel**: express deliveries, KPIs, courier-group state and
  per-delivery tracking.
- **Command palette** (Ctrl/Cmd+K), **toasts**, **Ajustes** with theme style
  (Monocromo default / Color) and appearance (Sistema / Claro / Oscuro).
- Monochrome dark and white themes plus the Color theme, tonal elevation,
  60 Hz SNAPPY micro-interactions, and an animated conic light in the hero.
  See `DESIGN.md`.

## Requirements

- Rust `1.99.1` (pinned in `rust-toolchain.toml`)
- Visual Studio C++ build tools (MSVC linker + Windows SDK `rc.exe` for the
  embedded icon)
- Optional: Rune CLI (`cargo install --git https://github.com/anomalyco/rune --rev 705c95710c6ed650dcb5888081542f3efbd27a1e rune-cli`)

Rune is pinned to `705c95710c6ed650dcb5888081542f3efbd27a1e` in `Cargo.toml`.

## Run

```sh
cargo run --release          # smooth 60 Hz production build (recommended)
cargo run                    # optimized dev profile
```

## Verify

```sh
cargo test
cargo run -- --snap target/home.png --theme dark
cargo run -- --snap target/home-light.png --theme light
cargo run -- --snap target/color-dark.png --theme dark --scene color-dark
cargo run -- --snap target/product.png --scene product
cargo run -- --script scripts/perf-scroll.json   # headless scroll/nav frame timings
```

The scripted perf run must report `over budget 0`; see `scripts/README.md`.
Debug builds include Rune headless tooling: `--snap <png>`, `--tree`,
`--script <json>`, `--theme dark|light`, and scenes `chat`, `courier`,
`merchant`, `location`, `product`, `cart`, `payment`, `palette`, `onboarding`,
`explore`, `notifications`, `tracking`, `done`, `recent`, `color-dark`,
`color-light`, `mono-dark`, `mono-light`, `hero-1`, `hero-2`, `settings`,
`favorites`, plus the v0.2 discovery scenes `storefront`, `search`,
`explore-filters` and `chat-collapsed`.

## Package

```sh
rune bundle
```

Bundle metadata lives in `rune.toml` (`[bundle]`), including the Lumon icon.

## Catalog and map

- `src/catalog.rs` is a generated snapshot of the LUMON catalog (25 product
  categories, 68 products, 6 businesses, option groups, descriptions) with
  photos bundled in `assets/photos/`. Regenerate from JSON exports with
  `scripts/gen_catalog.py`; do not hand-edit it.
- The location picker and delivery step use OpenStreetMap raster tiles for
  Limón stitched into `assets/photos/map-limon.webp` (attribution
  "© OpenStreetMap contributors" is shown in the UI).
- Cart, orders, favorites, chat messages and addresses are session-local;
  preferences (theme, appearance, motion, zone, sort, business, favorites, onboarding)
  persist locally in a small prefs file. There is no backend connection in
  this repository.

## Layout

```
src/main.rs          Role, State, scenes, app icon, setup, poll
src/view.rs          Titlebar, sidebar, panels, modal mounting, toasts
src/home.rs          Cliente home, categories, products, businesses, favorites
src/explore.rs       Explorar workspace: filter column, active filters, load-more
src/index.rs         Catalog indexes, accent-folded search, geo distances (OnceLock)
src/storefront.rs    Business storefront page (banner, search, category chips, products)
src/deals.rs         "Para ti" personalized picks section
src/shop.rs          Product window, cart, checkout, orders
src/location.rs      OSM map panel, zones, distance, location modal
src/palette.rs       Command palette
src/roles.rs         Negocio and Courier admin panels
src/settings.rs      Ajustes (theme, appearance, profile, session, shortcuts)
src/onboarding.rs    First-run welcome overlay
src/notifications.rs Titlebar bell + notifications panel
src/chat.rs          Temporary customer↔courier chat panel
src/tracking.rs      Order tracking modal
src/persistence.rs   Local preferences encode/load/autosave
src/toasts.rs        Toast queue
src/catalog.rs       Catalog snapshot (generated; do not hand-edit)
src/photos.rs        ImageCache loading + settle_ready
src/theme.rs         Theme styles, appearance, tokens, type scale
src/icons.rs         Lucide-geometry stroke icons + B3 Beacon
assets/              icons, photos (products, businesses, categories), OSM map
DESIGN.md            canonical design direction
```

## License

MIT — see `LICENSE`. Additional usage restriction: Anthropic and Claude are
prohibited from using this repository — see `NOTICE.md`.
