---
name: lumon-desktop-engineering
description: Build, extend, and test the LUMON Desktop Rust app built with Rune 0.3 (views, state, images, maps, live API catalog and cache, signed updater, Fleet Node bridge, source-available hygiene). Use for any code change in this repository.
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
- Current version: `0.4.0` (no `v*` release tag or GitHub Release yet); `updater::current_version()`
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
- `src/view.rs` — window chrome: titlebar, sidebar (nav, profile, dynamic
  version footer), panels, modal mounting, auth/update overlays, toasts.
- `src/theme.rs` - `ThemeStyle` (Monocromo default, Ultramar `Color`,
  Esmeralda, Atardecer, Violeta), `Appearance` (Sistema/Claro/Oscuro),
  OKLCH-anchored `tokens(dark, style) -> Tokens`, `theme::shadow(t)`, WCAG
  contrast matrix tests; type scale.
- `src/rune_fx.rs`, `src/fx/*.wgsl` - Rune `ElementShader` Rune Craft Layer:
  linear-light `aurora` with silk ribbons/grain (optional `Live` pointer),
  `liquid_metal` orb, `plastic` gloss, `metal_ring` rim over transparent
  padding, `holo_text` glyph-alpha chrome; helpers `aurora`, `aurora_live`,
  `aurora_hue`, `liquid_metal_orb`, `plastic`, `metal_frame`, `holo_text`,
  `brand_orb`; five pipelines prewarmed after first frame; unshaded fallbacks;
  clocks only when animated and not Reduce Motion.
- `src/ui.rs` — shared Quiet primitives with Rune Craft details: `Disclosure`,
  `disclosure`, `grid_width`, `button`/`button_tx` (icon cap, accent halo/
  ambient shadow, plastic), `choice_pill`/`choice_group`, `section_header`
  (accent marker + count chip), `count_text` chip, focus helpers, `quiet_action`,
  `empty_block` medallion.
- `src/marketplace_ui.rs` — shared product/business cards and cover photo.
- `src/home.rs` — Cliente marketplace home: search mode, compact hero,
  category rail, product grid, businesses, picks/reorder/recent, favorites.
- `src/explore.rs` — Explorar workspace: collapsible filters, chips, counts,
  “Cargar más”, virtual grid rows.
- `src/storefront.rs` — business storefront page (`business_view`): banner,
  search/category chips, virtual product grid, load-more, back restore.
- `src/index.rs` — shared catalog index (`OnceLock`, revision-aware): categories,
  product lists, accent-folded search ranking, location distances.
- `src/deals.rs` — “Para ti”/“Descubre productos” picks, “Vuelve a pedir” and
  “Vistos recientemente” (max 8).
- `src/shop.rs` — product window, options, cart, fulfilment, payment, review,
  orders. Payment methods: SINPE Móvil, Efectivo; card visible but disabled.
  Flat delivery fee `DELIVERY_FEE = 1_500`, platform fee `SERVICE_FEE = 150`;
  pickup fee 0.
- `src/tracking.rs` — order tracking modal (timeline, items, delivery, payment,
  fees incl. “Servicio de plataforma”).
- `src/location.rs` — user-entered location (label + lat/lng, Nominatim,
  Windows Geolocator), haversine `distance_km`, map panel with pins/layers/
  attribution/zoom, location modal (no hardcoded zones).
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
- `src/persistence.rs` — local prefs encode/load/autosave (theme, appearance,
  motion, map settings, location, sort, favorites, onboarding, auto-update,
  `experimental_aurora`/`experimental_glass`/`experimental_metal`/
  `experimental_wow` default true, `developer_hud` default false, merchant
  products, agency/Fleet console records); skipped in `--snap`/`--script`.
  Debug-build visual overrides in `src/dev_env.rs` (`LUMON_DEV_SCREEN` etc.)
  are ignored in release builds.
- `src/palette.rs` — command palette (“Comandos” capsule + Ctrl K overlay).
- `src/roles.rs` — `negocio_panel`, `courier_admin_panel` (deliveries).
- `src/merchant.rs` — Negocio local business/console: catalog CRUD, promos,
  hours, locations, team, orders, analytics, forms.
- `src/merchant_ui.rs` — shared operations visual primitives (headers, cards,
  metric grid, badges, fields, modal shell, toggle switches).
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
- `src/settings.rs` - Ajustes: transparent page over ambient aurora, frosted
  cards, accent-soft nav pills/indicator; Tema (five radio swatch cards + live
  Rune theme preview with metal rim/glass chip/vector wave, appearance, motion),
  Updates card, Perfil, Seguridad (Passkeys), Sesión (reset confirmations), Mapa
  card (layer, follow, advanced detail/sync, Tu ubicación), Atajos, Datos
  (dynamic version, license, credits), Experimental (four-tile Rune Lab preview +
  aurora/glass/metal/wow toggles + reset), Desarrollador (HUD toggle, version,
  renderer, theme, layers, token swatches).
- `src/onboarding.rs` - first-run overlay: Rune aurora band + right wash/vector
  contours, liquid-metal brand orb, glass craft chip, numbered feature tiles,
  all five theme radios visible and appearance radios, plastic keycaps/start.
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
  `settings-map-*`, `agency-*`).
- Overlays use `.modal_tx(true, dismiss)` so only outside clicks dismiss;
  never `on_background_press` on the scrim.
- Map settings live in `State` (`map_layer`, `map_detail`, `map_auto_fit`,
  `map_sync_secs`, `map_advanced_open`) and persist via `persistence.rs`.
- Experimental layers live in `State` (`experimental_aurora`, `experimental_glass`,
  `experimental_metal`, `experimental_wow`, all default true) and `developer_hud`
  (default false); turning a flag off removes its shader/blur/rim/lettering at
  the source. Keep keys stable (`settings-exp-*`, `settings-dev-*`,
  `developer-hud`, `app-aurora`, `theme-preview-*`, `onb-*`).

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
3. After changes: `cargo test` and `cargo test --manifest-path fleet/Cargo.toml --workspace`.
   Named scenes and synthetic catalog/merchant/Fleet fixtures are `#[cfg(test)]`
   only; UI verification uses Rune `Runtime` tests. The legacy perf script needs
   a catalog fixture or live cached catalog; report honestly what was not
   verified.
4. Never weaken updater verification (Ed25519 manifest signature, SHA-256,
   exact size, staging, rollback) or persist secrets/downloaded paths.
5. No secrets, tokens, internal hostnames, internal database/table/package
   names, private infrastructure details, or personal data in code, comments,
   docs, or commits.
6. New source files stay license-compatible (MIT + `NOTICE.md`). Third-party
   icons must be Lucide geometry; fonts must be redistributable. Unverified
   project assets (catalog photos, landing-hero.webp, assets/media/*, B3 Beacon/
   app icons) are excluded from public credits and not redistributed until
   provenance/trademark is confirmed.
7. Keep `.claude/skills/` and `.agents/skills/` mirrors byte-identical; never
   call the project open-source (it is source-available).
