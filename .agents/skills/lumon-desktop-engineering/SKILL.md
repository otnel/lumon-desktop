---
name: lumon-desktop-engineering
description: Build, extend, and test the LUMON Desktop Rust app built with Rune 0.3 (warm matte editorial food-marketplace UI, views, state, images, maps, live API catalog and cache, signed updater, Fleet Node bridge, source-available hygiene). Use for any code change in this repository.
---

# LUMON Desktop — engineering guide

## Stack

- Rust edition 2024, toolchain pinned `1.99.1` in `rust-toolchain.toml`.
- UI: Rune `0.3` (`github.com/anomalyco/rune`, pinned rev in `Cargo.toml`).
  No webview, no JavaScript. Builds are offline-friendly after first fetch.
- **Windows-first**: Windows x64 is the supported build/update path. Windows
  uses `embed-resource` (`resources/windows/lumon.rc`) for the exe icon and
  `rune::set_app_icon_resource(1)`; other platforms use `rune::set_app_icon`.
- Dev profile is optimized (`opt-level 1`, deps `2`). Use release for real use:
  release ~0.6 ms CPU/frame vs ~27 ms in an unoptimized debug build.
- **Source-available, not open source**: MIT `LICENSE` + Anthropic/Claude usage
  restriction in `NOTICE.md`. Never call the project open-source.
- Current version: `0.5.1`; official releases are published on GitHub Releases; `updater::current_version()`
  reads the crate version and drives all version copy.

## Commands

```sh
cargo build --release          # production binary
cargo run --release            # run smooth build
cargo test                     # headless interaction tests (Runtime::new)
cargo clippy --all-targets
```

Production builds ship no bundled catalog or demo scenes. Named scenes and
synthetic catalog/merchant/Fleet fixtures are `#[cfg(test)]` only; UI tests
drive the Rune `Runtime` harness. Legacy `--snap`/`--scene` commands are not a
valid verification path. Scenes used by tests: `chat`, `courier`,
`merchant`, `location`, `product`, `cart`, `payment`, `palette`, `onboarding`,
`explore`, `notifications`, `tracking`, `done`, `recent`, `mono-dark`,
`mono-light`, `color-dark`, `color-light`, `emerald-dark`, `emerald-light`,
`sunset-dark`, `sunset-light`, `violet-dark`, `violet-light`, `hero-1`,
`hero-2`, `settings`, `favorites`, `update`, `signin`, `signup`, `verify`,
`storefront`, `search`, `explore-filters`, `chat-collapsed`, `courier-admin`,
`courier-invitations`, `courier-incidents`, `courier-reports`,
`courier-administration`, `merchant-setup`, `merchant-catalog`,
`merchant-promos`, `merchant-hours`, `merchant-locations`, `merchant-team`,
`merchant-analytics`, `signin-cloud`.

## Module map

- `src/main.rs` — `Role` (Cliente/CourierAdmin/Negocio), `State`, scenes,
  setup (`Photos::load`), `settle_ready`, `rest_after`, `poll` for toasts and
  fleet, icon embedding, early updater lifecycle.
- `src/view.rs` — window chrome: titlebar (Comandos/Avisos/Carrito capsules
  flat opaque `control` + `panel_border` hairline, no shadow; flat Ctrl K
  keycap), sidebar (fixed composition: brand slot, nav, profile, dynamic version
  footer; only finish changes; transparent over canvas/root aurora with no fill
  or right divider; active rail uses `accent_indicator`), workspace
  `panel_shell` (opaque `workspace = canvas.mix(panel, 0.55)` surface + 1 px
  `panel_border` hairline + soft shadow), panels, modal mounting, auth/update
  overlays, toasts; resolves tokens with
  `theme::tokens_with_accent(dark, s.theme_style, s.accent)`.
- `src/theme.rs` - `ThemeStyle` (seven matte palettes: `Mono` = **Carbón**
  default, `Color` = **Crema**, `Emerald` = **Matcha**, `Sunset` =
  **Terracota**, `Violet` = **Café**, `Cobalt` = **Cobalto** cobalt blue,
  `Gray` = **Gris** neutral white/black/gray with `neutral_tokens`;
  keys `theme-mono|color|emerald|sunset|violet|cobalt|gray`, `ALL` order and
  `next()` cycle Mono -> Color -> Emerald -> Sunset -> Violet -> Cobalt -> Gray -> Mono;
  aliases `carbon`, `crema`, `matcha`, `oliva`, `terracota`, `cafe`,
  `cobalt`/`cobalto`/`azul`/`ultramar`, `gris`/`gray`/`neutral`/`blanco`/`negro`
  accepted in palette/env/persistence),
  `AccentStyle` (eight curated accents: **Terracota** default, **Cobre**,
  **Cayena**, **Azafrán**, **Oliva**, **Vino**, **Cobalto**, **Gris**; keys
  `terracota|cobre|cayena|azafran|oliva|vino|cobalto|gris` + aliases; dark/light
  accent/ink pairs: Terracota `#CC4A12`/`#C2410C` white, Cobre
  `#B06131`/`#A65324` white, Cayena `#CE443A`/`#B3261E` white, Azafrán
  `#E0A12E` dark ink `#241503` / `#855600` white, Oliva `#7E9B4E` dark ink
  `#12170A` / `#4F6B2A` white, Vino `#C0486C`/`#8F2947` white, Cobalto
  `#3B6EEA`/`#2557C7` white, Gris `#DCDCDC` dark ink `#111111` / `#171717` white;
  each supplies accent, hover, press, accent_text,
  accent_soft/wash
  (16%/9% dark, 12%/8% light), accent_border, accent_indicator, on_accent,
  focus), `Appearance` (Sistema/Claro/Oscuro). `tokens(dark, style)` stays the
  default Terracota palette (Gray uses its neutral ink and Gray base accent);
  `tokens_with_accent(dark, style, accent)` is used
  by `view::view`; `accent_swatch(dark, accent)` feeds pickers. OKLCH-anchored
  warm matte tokens include `workspace = canvas.mix(panel, 0.55)` for the subtly
  differentiated workspace panel while the sidebar stays transparent over the
  root canvas/aurora, warm-black `theme::shadow(t)` (dark alpha 0.44 / light
  0.12), status soft tints 10% alpha, warning amber/success sage-olive/danger
  warm red/info warm blue, text secondary `#B8AFA4` dark / `#645B53` light.
  WCAG matrix tests include
  `every_accent_meets_contrast_across_themes_and_appearances` and
  `accent_styles_round_trip_keys_and_labels`; type scale `DISPLAY` 38/700 lh40
  tracking -1.1.
- `src/rune_fx.rs`, `src/fx/aurora.wgsl`, `src/fx/liquid_glass.wgsl` - two
  active/prewarmed `ElementShader`s (`shader_specs()` returns 2 specs): the warm
  `aurora` (drifting theme mesh with silk ribbons/grain, optional `Live` pointer
  and output alpha; helpers `aurora`, `aurora_live`, `aurora_hue`; used at
  reduced warm intensity for landing/onboarding/settings preview/hero/app
  ambience) and `liquid_glass` (warm glossy liquid-glass surface for the
  location-gate floating address box only via `liquid_glass_surface`: theme
  `panel` base, two drifting caustic ribbons, top gloss sheen, bottom
  reflection and accent rim; no chrome/metal). Clocks attach only when animated
  and not Reduce Motion (liquid glass holds a still glossy pose).
  `plastic`, `metal_frame`, `holo_text` are passthroughs returning `El`
  unchanged; `brand_orb` (name kept) returns a flat theme-tinted `BEACON` SVG
  icon only (no circle/shader/shadow/animation); `liquid_metal` orb/spec code
  removed. Existing `src/fx/{liquid_metal, metal_ring,holo_text,plastic}.wgsl`
  remain unused and are not compiled in.
- `src/ui.rs` — shared Quiet primitives with warm matte details:
  radius constants `CARD_RADIUS=18`, `POPOVER_RADIUS=20`, `DIALOG_RADIUS=26`,
  `CONTROL_RADIUS=12` (sidebar `PANEL_RADIUS=22` in `view.rs`); `Disclosure`,
  `disclosure`, `grid_width`, `button`/`button_tx` (icon cap, selected accent
  fill, warm ambient shadow only, no colored halo or accent glow; `plastic`
  passthrough),
  `choice_pill`/`choice_group`, `section_header`, `count_text`, focus helpers,
  `quiet_action`, `empty_block` medallion, and horizontal rail helpers `rail`
  (scroll_x_wheel + mouse drag + wheel/trackpad on_wheel translation) and
  `rail_nav` (accessible prev/next buttons calling `tx.scroll_by_f64`). Use
  `rail` for every horizontal shelf and put `rail_nav(key, t)` in its header.
- `src/diagnostics.rs` — process/frame diagnostics; `record_frame` also feeds
  `live_fps()` (half-second drawn-frame window, `None` while idle/headless),
  shown in the developer HUD. `src/main.rs` holds `AMBIENT_FPS = 60.0` and
  `UNFOCUSED_FPS = 15.0` for `.ambient_fps()` / `.unfocused_fps()`; Rune
  steered pacing keeps interaction at display refresh (120 Hz on 120 Hz
  panels).
- `src/marketplace_ui.rs` — shared product/business cards and cover photo;
  `PRODUCT_CARD_W=212`, `PRODUCT_CARD_H=238`, `PRODUCT_PHOTO_H=132`,
  `chip_row` (selected quick chips solid warm cream in dark / charcoal in
  light with canvas ink; filter rows/choice pills keep `accent_soft`),
  `catalog_search` (48 px flat matte panel + hairline, no shadow, `/` keycap,
  Enter submits, sliders filter button opening Explorar filters), opaque `panel` cards radius
  18 with inset 6 px / radius 10 photos, 32 px heart and quick-add/options
  circles.
- `src/map_home.rs` - default Cliente Inicio map home: full-bleed cover tile map
  centered on the persisted user location (`home-map`, `home-map-stage`,
  `home-map-canvas`), pan/zoom (session-only `home_map_center/zoom/drag_start`,
  default 13, clamp 9..layer max, wheel + `home-map-zoom-in/-out`, recenter
  `home-map-locate`), accent business markers at each shop's exact registered
  `lat`/`lng` from the public business card (no placeholder/fan-out;
  `business_marker_style`, `home-map-marker-{idx}`), saved-location pin
  (`home-map-user-pin`), attribution + compact-aware legend, top-right location
  pill (`home-map-location`), minimal floating card (`home-map-card`): distance
  sorted business list (`home-map-businesses`, rows `home-map-business-{idx}`,
  `home-map-fit` when none visible) -> products inside the card
  (`home-map-detail`, `home-map-products`, product rows `home-map-product-{idx}`
  open the product window, back `home-map-card-back`, `Transition::none()`),
  `home-map-card-toggle` minimizing the card to a compact `Negocios · N` pill
  and reopening it (`home_map_card_open`),
  and top-left segmented Mapa/Catálogo toggle (`home-view-toggle`,
  `home-view-map`, `home-view-catalog`; catalog feed uses compact
  `catalog_map_button` with `home-view-map` in its top row). Card scrollers keep
  32 px bottom padding.
- `src/home.rs` - Cliente catalog feed ("Catálogo" mode, `home_catalog`): search
  mode, hero (wide 192 /
  compact 144, 50/50 copy+photo, reduced warm aurora under veil, amber dot +
  "SELECCIÓN DEL BARRIO", DISPLAY 38/40, accent "Ver producto →" CTA defaulting
  to Terracota, `canvas` 62% translucent price chip, circular glass
  arrows/counter/dots), category rail, product grid, businesses,
  picks/reorder/recent, favorites; `home-scroll` and `favorites-scroll` use
  32 px bottom padding.
- `src/explore.rs` — Explorar workspace: opaque panel view (one active view
  per navigation, no ghosting), collapsible filters, chips, counts, “Cargar
  más”, virtual grid rows using shared `PRODUCT_CARD_H`, results scroller with
  32 px bottom padding.
- `src/storefront.rs` — business storefront page (`business_view`): banner
  with warm-black scrim, search/category chips, virtual product grid using
  shared `PRODUCT_CARD_H`, load-more, back restore, 32 px bottom padding (dead
  local card constants removed).
- `src/index.rs` — shared catalog index (`OnceLock`, revision-aware): categories,
  product lists, accent-folded search ranking, location distances.
- `src/deals.rs` — “Para ti”/“Descubre productos” picks (250×104 opaque
  `panel`), offer cards (296×108 opaque `panel`), “Vuelve a pedir” and
  “Vistos recientemente” (max 8).
- `src/shop.rs` — product window, options, cart, fulfilment, payment, review,
  orders; product/cart/fulfillment/payment/review/done and orders scrollers
  use 32 px bottom padding; titlebar cart capsule is flat opaque `control` +
  hairline. Payment methods: SINPE Móvil, Efectivo; card visible but disabled.
  Flat delivery fee `DELIVERY_FEE = 1_500`, platform fee `SERVICE_FEE = 150`;
  pickup fee 0.
- `src/tracking.rs` — order tracking modal (timeline, items, delivery, payment,
  fees incl. “Servicio de plataforma”); tracking body scrolls with 32 px bottom
  padding.
- `src/location.rs` - user-entered location (label + lat/lng, Nominatim,
  Windows Geolocator), haversine `distance_km`, map panel with pins/layers/
  attribution/zoom, location modal (no hardcoded zones), and the clean
  post-login location gate `setup_overlay`: stage one centered address input
  on the plain canvas (`location-setup-input-stage`), Enter/Buscar or Elegir
  en el mapa transitions to stage two full-window cover map
  (`location-setup-fullmap`, `location-setup-map-box` with
  `rune_fx::liquid_glass_surface` + `BackdropBlur`) with focused floating
  input, resolved-address confirm row and map-click autosave; both stages call
  `apply_draft`; `setup_overlay` is mounted by `view.rs` when
  `location_setup && !onboarding && !auth.open && !landing`. Launch landing
  auto-entry lives in `src/landing.rs` (`step_auto_entry` /
  `advance_auto_entry`, `LANDING_AUTO_ENTER_SECS = 1.15`). The saved
  `location=` preference centers the map home; `apply_draft` resets the
  session map camera and card detail.
- `src/map_tiles.rs` — `MapLayer` (Mínimo default, Oscuro, Calles,
  OpenStreetMap), `MapDetail` (Amplia/Barrio/Cercana), attribution, max zoom,
  `TileView` projection + tile layer with parent/child fallback.
- `src/map_cache.rs` — disk tile cache (layer key + numeric z/x/y, max 2 MB).
- `src/cloud.rs` — LUMON API client (`users.me`, Google/Apple/
  passkey handoff, provider probe), Nominatim geocoding, Windows Geolocator
  events, tile fetch (center-out, parallel bounded pool, retry backoff), config.
- `src/auth.rs` — local fallback auth store (headless/tests), auth overlay,
  password reveal, sign-out cleanup, account popover.
- `src/auth_validate.rs` — sign-up validation mirroring the API contract.
- `src/photos.rs` — `ImageCache` (hero, map fallback, tiles, catalog photos,
  remote API images); `ready()` gates headless snaps.
- `src/transition.rs` — update-only transition: `SwapKind::Update`, 1.7 s
  state machine, `HotSwapCompositor` WGSL prismatic refraction wave, inert
  effect slot, transparent/Reduce Motion fallback; no mask on navigation.
- `src/updater/` — signed GitHub Releases updater (`manifest`, `verify`,
  `install`, `state`, `worker`, `tests`): Ed25519 manifest signature, semver,
  SHA-256 + size, staging, versioned installs, launcher/helper, startup
  rollback, `auto_check`, `update-state.json`.
- `src/catalog.rs` — runtime catalog overlay (`revision()`); production has no bundled catalog. `src/catalog_cache.rs` caches API catalog/media.
- `src/persistence.rs` — local prefs encode/load/autosave (theme with aliases
  `carbon|crema|matcha|oliva|terracota|cafe|cobalt`/`cobalto`/`azul`/`ultramar`,
  `accent=<key>` via
  `AccentStyle::key()`/`from_key()` with aliases, appearance, motion, map
  settings, location, sort, favorites, onboarding, auto-update,
  `experimental_aurora`/`experimental_glass`/`experimental_metal`/
  `experimental_wow` default true, `developer_hud` default false, merchant
  products, agency/Fleet console records); skipped in `--snap`/`--script`.
  Debug-build visual overrides in `src/dev_env.rs` (`LUMON_DEV_SCREEN` etc.)
  are ignored in release builds.
- `src/palette.rs` — command palette (“Comandos” capsule flat opaque `control` +
  `panel_border` hairline; flat Ctrl K keycap; flat 1 px `panel_border` top
  line on the dialog) with named theme actions, appearance actions and
  `Usar acento <label>` (`AccentStyle` + keywords), plus new/old theme keyword
  aliases.
- `src/roles.rs` — `negocio_panel`, `courier_admin_panel` (deliveries).
- `src/merchant.rs` — Negocio local business/console: catalog CRUD, promos,
  hours, locations, team, orders, analytics, forms; page scrollers use 32 px
  bottom padding.
- `src/merchant_ui.rs` — shared operations visual primitives (headers, cards,
  metric grid, badges, fields, modal shell, toggle switches, `page_scroll` with
  32 px bottom padding).
- `src/agency.rs` — Courier admin dashboard bound to signed-in owner; node-only
  Panel/Couriers with side-by-side map/detail, marker descriptor/legend,
  10-minute trail, KPIs, permission gating and confirm hooks.
- `src/agency_ops.rs` — Fleet console: node-only invites (QR/code, detail
  sheet), incidents (create/triage, consult sheet), reports (Core order KPIs +
  clipboard CSV with formula mitigation), simplified Administración with
  disclosures, retention toggles/purge, virtualized audit, role preview.
- `src/fleet_node/` — Fleet Node bridge (`config`, `model`, `client`, `actions`,
  `managed`, `tests`): one-click managed local node (issuer metadata, local
  config, bundled `fleet-node` sidecar, OpenTunnel default, `/healthz`,
  auto-start), REST + WebSocket `/fleet/v1/admin/live` (`Authorization: Bearer`,
  never token-in-URL), stale GPS threshold, trail, profile sync, order metrics,
  invite QR, memory-only secrets. Env overrides `LUMON_FLEET_NODE_URL`/
  `LUMON_FLEET_ADMIN_TOKEN`.
- `src/settings.rs` - Ajustes: flat full-width layout (no 820 px cap, no drop
  shadows on cards/swatches/preview/pills; crisp 1 px hairlines so nothing is
  clipped by the scroll viewport); page pt/pb 12, rows py 9, blocks py 8;
  Estilo block uses two compact dropdown rows instead of inline grids:
  `settings-theme-dropdown` and `settings-accent-dropdown` (closed by default)
  open window-root anchored menus (`theme-dropdown-menu` /
  `accent-dropdown-menu`) via `State::theme_menu_open` / `accent_menu_open`;
  `view.rs` mounts them with a transparent `settings-dropdown-dismiss` layer
  while settings is open. Option keys stay `theme-mono|color|emerald|sunset|
  violet|cobalt|gray` and `accent-terracota|cobre|cayena|azafran|oliva|vino|
  cobalto|gris`; selecting applies live and closes the menu; reset theme and
  menu flags on navigation/back. Preview 140 px; live
  `theme-preview` with reduced warm aurora + token controls reflecting the
  selected accent + flat brand, glass chip blur gated by `experimental_glass`,
  opaque panel cards, 32 px bottom padding; Tema, Updates, Perfil, Seguridad
  (Passkeys), Sesión (reset confirmations), Mapa, Atajos, Datos (dynamic
  version, license, credits), Experimental (four-tile Rune Lab gallery
  `settings-exp-preview-aurora|glass|metal|wow`; persisted toggles "Campo
  aurora Rune", "Cristal y desenfoque", "Cristal cálido"
  (`settings-exp-metal-row`/`experimental_metal`), "Contraste editorial"
  (`settings-exp-wow-row`/`experimental_wow`) + reset, all default ON),
  Desarrollador (HUD toggle default OFF, version, renderer, theme/appearance,
  active layers "Aurora · Cristal · Cálido · Contraste" — `experimental_wow`
  label is "Contraste" while its lab tile stays "Wow"/"Sombra cálida" — live
  fps, "Ritmo de cuadros" `60 fps · 120 Hz · 15 Hz`, token swatches).
  "Restablecer tema" and Preferences reset restore Carbón/Terracota/Sistema/
  motion (and Space Grotesk/defaults).
- `src/onboarding.rs` - first-run overlay: reduced warm Rune aurora band +
  right wash/vector contours with no radial glow or conic sheen, flat brand
  mark, matte craft chip, numbered feature tiles, all seven theme radios visible
  (Carbón/Crema/Matcha/Terracota/Café/Cobalto/Gris; keys `onb-mono|color|
  emerald|sunset|violet|cobalt|gray`) and appearance radios, warm matte
  keycaps, matte accent start button.
- `src/toasts.rs` — `push(state, tx, text, kind)`, `poll`, `view`.
- `src/icons.rs` — Lucide-geometry stroke icons + LUMON B3 Beacon.
- `src/notifications.rs`, `src/chat.rs`, `src/roles.rs` — bell/popover,
  temporary delivery chat, role panels.

## State conventions

- `State` lives in `src/main.rs`; handlers are closures `|state: &mut State|`
  or `|state: &mut State, tx: &mut Tx|`. No globals, no `unsafe`.
- Views take `(&State, &Tokens)` (or `&mut Cx<State>` at the root) and receive
  all data via `State`.
- Keys (`El::key`) are stable identifiers used by tests (`product-{idx}`,
  `business-{idx}`, `cat-{n}`, `nav-{n}`, `quick-add-{idx}`, `fav-{idx}`,
  `settings-map-*`, `agency-*`). Theme option keys
  `theme-mono|color|emerald|sunset|violet|cobalt|gray` and onboarding keys stay stable.
- Overlays use `.modal_tx(true, dismiss)` so only outside clicks dismiss;
  never `on_background_press` on the scrim.
- Map settings live in `State` (`map_layer`, `map_detail`, `map_auto_fit`,
  `map_sync_secs`, `map_advanced_open`) and persist via `persistence.rs`.
- Accent state lives in `State.accent` (`theme::AccentStyle`, default
  Terracota), changed via `State::set_accent`; persistence writes
  `accent=<key>`; Ajustes menu option keys `accent-terracota`, `accent-cobre`,
  `accent-cayena`, `accent-azafran`, `accent-oliva`, `accent-vino`,
  `accent-cobalto`, `accent-gris` inside `accent-dropdown-menu`; reset
  theme/preferences restore Terracota.
  Selection updates all accent-dependent controls and `theme-preview`
  instantly. Keep `AccentStyle` keys, labels and aliases stable.
- Experimental layers live in `State` (`experimental_aurora`, `experimental_glass`,
  `experimental_metal`, `experimental_wow`, all default true) and `developer_hud`
  (default false, persisted off). Keep keys stable (`settings-exp-*`,
  `settings-dev-*`, `developer-hud`, `app-aurora`, `theme-preview-*`, `onb-*`);
  labels are "Campo aurora Rune", "Cristal y desenfoque", "Cristal cálido",
  "Contraste editorial"; developer active-layer labels are "Aurora", "Cristal",
  "Cálido" and "Contraste" (`experimental_wow`; lab tile stays "Wow"/"Sombra
  cálida"). Turning a flag off removes its layer at the source; theme-preview
  `BackdropBlur` is applied only when `experimental_glass` is true.
- Sidebar composition is fixed (brand slot, nav, profile, version order and
  positions); only finish is defined by tokens. Hero (192 wide / 144 compact)
  and product card metrics come from `home.rs` / `marketplace_ui.rs` constants;
  keep virtual layouts on shared `PRODUCT_CARD_H`. Landing glow loops honor
  Reduce Motion and the wordmark has no text shadow; onboarding band has no
  radial glow or conic sheen.

## Images, maps and tiles

- `ImageCache::new(waker)` in `AppSpec::setup`; decode is async. Headless
  snapshots wait via `App::settle_ready(Duration::from_secs(5), |s| s.photos_ready())`.
- `load_scaled(bytes, points, 2.0)` keeps memory bounded. Never block the UI
  thread on decode; fallback renders skeleton/shimmer.
- Map tiles fetch one zoom above logical zoom (2× sharp), center-out, bounded
  parallel pool (6 Esri / 2 OSM), disk cache in `%APPDATA%\lumon-desktop\map-cache` (XDG cache fallback), cached
  parent/child fallback. Bundled `map-limon.webp` is offline/headless fallback.
- Attribution stays visible per layer in map captions and Ajustes → Datos.
- Map markers are the documented accent-fill exception; use `node_marker` and
  the legend, never ad-hoc pin colours.

## Catalog data

- `src/catalog.rs` is runtime catalog code (no bundled production catalog);
  legacy `scripts/gen_catalog.py` is not part of the runtime path
  set in `LUMON_EXPORT_DIR` (default: system temp): `roots.json`,
  `products_full.json`, `businesses_full.json`, `optgroups.json`,
  `optrows.json`. Images live in `assets/photos/{products,businesses,categories}`.
- Products carry option groups (`OptionGroup`/`OptionChoice`) from the catalog
  export; prices are whole CRC colones. Categories in the UI are derived from
  products so zero-product categories never appear.
- Map: bundled Limón fallback raster from z14 tiles; live maps use Esri/OSM
  tile layers (`map_tiles.rs`). Attribution must stay visible.
- Checkout fees: delivery `₡1.500` + `₡150` service fee; pickup fee 0. Payment:
  SINPE Móvil, cash; card disabled (“Próximamente”). Never show a fake SINPE
  account or fake order state; local checkout discloses no real payment.

## Engineering rules

1. Read the files, callers, and tests before editing. Keep diffs reviewable.
2. Preserve keys, public functions, and the profile separation.
3. Keep the warm matte editorial direction: opaque matte surfaces, hairline
   borders, user-selectable accents (default Terracota), 32 px bottom scroll
   padding (including product/cart/fulfillment/payment/review/done/orders/
   tracking), no coloured accent glow shadows on buttons, cart badge, toggles,
   selected chips or theme swatches, and no metallic/gamer styling. Service
   accent tokens only through `theme::tokens_with_accent(dark, style, accent)`
   (`State.accent`; default `tokens` stays Terracota, Gray theme uses neutral
   ink + Gray base accent); keep all eight `AccentStyle` accents WCAG-validated
   across all seven themes/appearances. Do not
   reintroduce metal/holo/plastic/liquid-metal shaders; only the `aurora` and
   location-gate `liquid_glass` shaders are active/prewarmed. `BackdropBlur`
   stays limited to modal scrims (sigma 10), the theme-preview/lab glass tile
   while `experimental_glass` is on, and the location-gate floating address box. Keep the sidebar composition fixed and use
   `marketplace_ui::chip_row` for quick-chip selection. Titlebar
   Comandos/Avisos/Carrito capsules and Ctrl K keycap are flat; command palette
   top line is a flat 1 px hairline.
4. Keep frame pacing at `AMBIENT_FPS=60.0`, `UNFOCUSED_FPS=15.0` and display-
   refresh interaction; the developer HUD shows live fps and pacing row
   `60 fps · 120 Hz · 15 Hz`.
5. After changes: `cargo test` and `cargo test --manifest-path fleet/Cargo.toml --workspace`.
   Named scenes and synthetic catalog/merchant/Fleet fixtures are `#[cfg(test)]`
   only; UI verification uses Rune `Runtime` tests. The legacy perf script needs
   a catalog fixture or live cached catalog; report honestly what was not
   verified.
6. Never weaken updater verification (Ed25519 manifest signature, SHA-256,
   exact size, staging, rollback) or persist secrets/downloaded paths.
7. No secrets, tokens, internal hostnames, internal database/table/package
   names, private infrastructure details, or personal data in code, comments,
   docs, or commits.
8. New source files stay license-compatible (MIT + `NOTICE.md`). Third-party
   icons must be Lucide geometry; fonts must be redistributable. Original
   project brand assets (B3 Beacon mark and app icons) are under MIT `LICENSE` +
   `NOTICE.md` and documented in `ASSETS.md`; historical catalog photos,
   `landing-hero.webp` and `assets/media/*` are excluded absent documented
   rights.
9. Keep `.claude/skills/` and `.agents/skills/` mirrors byte-identical; never
   call the project open-source (it is source-available).
10. Accent tests to keep green: `settings_accent_picker_switches_persists_and_resets`,
    `palette_sets_named_accent`,
    `accent_styles_round_trip_keys_and_labels`,
    `every_accent_meets_contrast_across_themes_and_appearances`.
