# CLAUDE.md — Lumon Desktop

Lumon Desktop is a standalone **source-available** Rust desktop app for LUMON
(`github.com/otnel/lumon-desktop`), built with the Rune UI framework. Use is
governed by the MIT `LICENSE` together with the usage restriction in `NOTICE.md`;
it is **not OSI-approved open source** — never call it open-source. Windows is
the supported first-class build/update path. Current version: **0.5.0**
(version text is dynamic from `updater::current_version()`; official releases
are published on GitHub Releases).

Read `AGENTS.md` and `DESIGN.md` first. This file is the fast operating map.

## Mandatory skills (load before code or UI changes)

1. `lumon-desktop-design` — `.claude/skills/lumon-desktop-design/SKILL.md`
   (mirrored byte-identically in `.agents/skills/`)
2. `lumon-desktop-engineering` — `.claude/skills/lumon-desktop-engineering/SKILL.md`
   (mirrored byte-identically in `.agents/skills/`)

## UI/UX standard

We are obsessively, professionally UI/UX-driven. Every change must be
commercial **and** operational, 60 Hz smooth, with Rune micro-interactions
that feel deliberate. Concrete rules live in `AGENTS.md` and `DESIGN.md`.

- Themes: Monocromo (dark and white) is the main theme; Ultramar (`Color`),
  Esmeralda, Atardecer and Violeta are additional color themes. All use
  OKLCH-anchored tokens with tinted neutral ladders; Appearance Sistema / Claro /
  Oscuro in Ajustes. Onboarding shows all five theme radios at once; the palette
  offers direct named theme and explicit Sistema/Claro/Oscuro actions.
- Quiet Interface: one hierarchy per view, selected = `accent_soft` +
  `accent_text` + `accent_border`, unselected controls `control_border`, accent
  fill only for primary CTA/active progress/indicators, opaque `on_accent`,
  reset confirmations with focus on Cancelar, and the Rune Craft Layer
  (`src/rune_fx.rs`, `src/fx/*.wgsl`): ambient shell aurora, linear-light
  aurora fields with silk ribbons, liquid-metal orbs and `metal_frame` rims,
  chrome `holo_text` on listed brand/hero/preview/lab surfaces, plastic
  buttons/pills/quick-add/keycaps, soft ambient shadows on floating
  layers/panels/cards/buttons, blurred scrims and glass popovers/dialogs/cards,
  vector curves/contours/orbital arcs, and live pulses/glints. Shared UI/card/
  operations primitives carry icon caps, count chips, medallions, hover rails
  and token swatches. Data panels stay opaque; map markers remain the documented
  accent exception. Ajustes → Experimental toggles the four layers (all ON by
  default); Ajustes → Desarrollador hosts the persisted HUD and token strip.
- Layout: borderless titlebar, collapsible sidebar (~20%) on the canvas, two
  floating panels split ~40/40 only when the temporary customer↔courier chat
  has an active order, otherwise one panel.
- Cards are designed for their job: fixed rhythm, image first, 2-line name
  clamp, real price, business and category, clear hit area.
- Modals dismiss only on outside click, close button, or Escape.

## Modules

- `src/main.rs` — entry, `Role`, `State`, test-only scenes, photo setup,
  persistence wiring, poll hook, icon embedding, app icon, debug-only visual
  overrides (`LUMON_DEV_SCREEN/THEME/APPEARANCE/SETTINGS_SECTION/AURORA/GLASS/
  METAL/WOW/HUD/REDUCE_MOTION`, ignored in release via `dev_env`).
- `src/view.rs` — shell: titlebar (sidebar toggle, command capsule “Comandos”,
  notifications bell, cart), collapsible sidebar (profile nav, profile chip,
  dynamic version footer), floating panels, modal mounting, toasts, auth/update
  overlays. Pre-rotated B3 Beacon paths (canonical geometry rotated 180° about
  256,256; do not drop it).
- `src/theme.rs` - `ThemeStyle` (seven matte themes: Carbón `Mono` default,
  Crema `Color`, Matcha `Emerald`, Terracota `Sunset`, Café `Violet`, Cobalto
  `Cobalt`, Gris `Gray` neutral white/black/gray), `AccentStyle` (eight
  accents incl. Gris), `Appearance` (Sistema/Claro/Oscuro),
  OKLCH-anchored `tokens(dark, style) -> Tokens`, `theme::shadow(t)` and the
  WCAG contrast matrix tests; type scale.
- `src/rune_fx.rs`, `src/fx/*.wgsl` - Rune `ElementShader` Rune Craft Layer:
  `aurora.wgsl` (linear-light mesh + silk ribbons + grain, optional `Live`
  pointer), `liquid_metal.wgsl`, `plastic.wgsl`, `metal_ring.wgsl` (rim over
  transparent padding), `holo_text.wgsl` (glyph-alpha chrome sheen), and
  helpers `aurora`, `aurora_live`, `aurora_hue`, `liquid_metal_orb`,
  `plastic`, `metal_frame`, `holo_text`, `brand_orb`; all five prewarmed via
  `App::prewarm_shaders`; unshaded fallbacks; clocks only when animated and not
  under Reduce Motion.
- `src/ui.rs` — shared Quiet Interface primitives with Rune Craft details:
  `Disclosure`, `disclosure` (circled chevron), `grid_width`,
  `button`/`button_tx` (icon cap, accent halo/ambient shadow, plastic on
  primary/secondary/danger), `choice_pill`/`choice_group` (selected dot),
  `section_header` (accent marker + count chip), `count_text` chip, focus
  helpers, `quiet_action`, `empty_block` (layered medallion), geometry/button
  constants.
- `src/marketplace_ui.rs` — shared product/business cards and cover photo
  (`product_card`, `business_card`, `ProductCardOptions`), used by Home,
  Explorar, storefronts, deals and favorites.
- `src/map_home.rs` — default Cliente Inicio map home: full-bleed interactive
  tile map centered on the persisted user location, accent business markers at
  each shop's real registered `lat`/`lng` (no placeholder fallback), saved-location pin, attribution/legend/zoom/
  recenter, minimal floating card listing businesses and showing a business's
  products inside the card (minimizable/expandable via `home-map-card-toggle`),
  Mapa/Catálogo segmented toggle; catalog feed
  (`home_catalog`) keeps a compact Mapa return button.
- `src/home.rs` — Cliente catalog feed ("Catálogo" mode): compact bounded
  sections with "Ver todos", 144 px hero carousel, global search mode with
  recent searches, location trigger, category rail, "Para ti"/"Descubre
  productos" picks, bounded product grid with sort/favorites/quick-add, nearby
  businesses sorted by distance, Recientes, Favoritos panel, role landings.
- `src/explore.rs` — Explorar workspace: collapsible filter column
  (hierarchical categories, searchable business selector, price and distance
  bands, sort), active-filter chips, honest counts and incremental
  "Cargar más" pagination.
- `src/storefront.rs` — dedicated business storefront page (`business_view`):
  banner and real metadata, storefront search and category chips, bounded
  virtual product grid with load-more, back control restoring the previous
  section.
- `src/index.rs` — shared catalog index built once with `OnceLock` and rebuilt
  when the runtime catalog revision changes: categories sorted by count
  (`CategoryInfo`), one-based category product lists, per-business product
  lists, accent-folded search ranking (`search_products`) and user-location
  business/product distances + distance-sorted products.
- `src/deals.rs` — "Para ti" picks derived from favorites and orders (honest
  catalog fallback "Descubre productos" without history), "Vuelve a pedir"
  reorder strip and the session-local "Vistos recientemente" strip (max 8,
  hidden when empty).
- `src/shop.rs` — product window (options from the catalog, 780×540), cart,
  checkout (pickup / express delivery, SINPE Móvil, cash, disabled card),
  review, confirmation, Pedidos panel. Desktop local delivery is a flat
  ₡1.500 (`DELIVERY_FEE`) plus a fixed ₡150 platform service fee
  (`SERVICE_FEE`); local checkout discloses it processes no real payment.
- `src/tracking.rs` — order tracking modal (status timeline incl. pickup
  "Listo para retirar"/"Retirado", items, delivery, payment, fees).
- `src/location.rs` — user-entered location (label + lat/lng, Nominatim
  geocode, Windows OS-permission device location), haversine distance, map
  panel with pins/layers/attribution/zoom controls, location modal (no
  hardcoded zone presets), and the clean two-stage location gate
  (`setup_overlay`: centered address input -> full-window map with floating
  liquid-glass address box; `apply_draft` resets the map-home camera/detail and
  preserves the saved user location).
- `src/map_tiles.rs` — `MapLayer` (Mínimo default, Oscuro, Calles, OpenStreetMap)
  + `MapDetail` (Amplia/Barrio/Cercana), attribution, per-layer max zoom,
  `TileView` Web Mercator projection and tile layer rendering with cached
  parent/child fallback.
- `src/map_cache.rs` — persistent disk tile cache under `%APPDATA%\lumon-desktop\map-cache` on Windows (XDG cache fallback)
  (paths use only layer key + numeric z/x/y; max 2 MB/tile).
- `src/cloud.rs` — LUMON API client (`https://api.pymeshub.lat`,
  `LUMON_API_URL` override): reqwest + rustls blocking HTTP on worker threads,
  email/password/sign-up/verify/resend/sign-out, `users.me` role
  resolution, Google OAuth deep link (`pymeshub://auth/google`), Apple/passkey
  browser handoff (`pymeshub://auth/desktop?ticket=…` exchanged at
  `/auth/desktop/exchange`), passkey capability probe, Nominatim geocoding,
  Windows Geolocator permission/events, and center-out parallel map tile
  fetch with retry backoff. Worker polling drains results; bearer token is
  stored outside the repo in the config directory. `LUMON_WEB_URL` overrides
  the public site origin (`https://lumon.sh`).
- `src/auth.rs` — local fallback account store (headless/tests: PBKDF2-HMAC-SHA-256
  digests, `session.txt`, `email-outbox.txt`), auth overlay states (sign-in,
  register, verify, role select), password reveal, sign-out cleanup and
  account popover.
- `src/auth_validate.rs` — registration validation mirroring the LUMON Core
  contract: delegated-TLD email, Costa Rican cédula, four-part legal name and
  12-character password.
- `src/photos.rs` — `ImageCache` loading for hero, bundled map fallback, map
  tiles, catalog photos and remote API images; `ready()` gates headless snaps.
- `src/transition.rs` — update-only transition (`SwapKind::Update`, 1.7 s
  state machine, `HotSwapCompositor` full-window WGSL prismatic refraction
  wave with lens field, chromatic aberration, bloom, perimeter leaks and
  particles, inert backdrop effect slot); bottom-left update prompt
  (`update_available`) accept/dismiss + post-update notice; accepting a
  prepared update commits it after the wave settles and requests quit so the
  helper relaunches the new version; navigation, profile, storefront, theme and
  appearance changes never mask; transparent fallback and Reduce Motion instant
  cut. The Rune Craft Layer is shipped in `src/rune_fx.rs` + `src/fx/*.wgsl`
  (ElementShader aurora/liquid-metal/plastic/metal_ring/holo_text, BackdropBlur
  scrims/glass popovers/cards, soft shadows, vector curve/contours/orbital
  arcs, live pointer/pulses/glints); full `rune-fx` layer pipeline and
  `rune-light` remain NOT shipped (DESIGN.md 14.3).
- `src/updater/` - signed GitHub Releases updater (`manifest`, `verify`,
  `install`, `state`, `worker`, `bridge`, `tests`). Fetches `manifest.json` +
  `manifest.sig` from the latest release (`LUMON_UPDATE_MANIFEST_URL` /
  `LUMON_UPDATE_SIGNATURE_URL` dev overrides), verifies an embedded Ed25519
  public key (`ring`), compares semver, streams artifacts while checking
  SHA-256 + size, stages under `%LOCALAPPDATA%\Lumon\staging`, then installs
  `versions/<version>/` with `lumon-desktop.exe` + `fleet-node.exe`.
  `update-state.json` tracks current/previous/pending/attempts/confirmed;
  root launcher starts the active version; `--update-helper` relaunches after
  the old process exits; a version that crashes before confirming setup rolls
  back on next launch. Confirmed launches prune older `versions/` and
  `staging/` entries. `bridge.rs` performs the one-time 0.3.2 migration to the
  persistent shell layout (`lumon-shell.exe` + `runtimes/versions/<version>/`
  from signed `manifest-v2`); the root launcher then forwards to the shell.
  `auto_check` is persisted; `LUMON_UPDATE_INSTALL_ROOT` overrides the install
  root for tests/dev. Never persists secrets or downloaded paths; no `unsafe`.
  `current_version()` is the crate version.
- `crates/lumon-shell` - persistent native shell window for personal installs:
  versioned runtime hosting, in-window update lens swap, signed `manifest-v2`
  runtime + Fleet Node updates, manual/periodic checks, single-instance and
  `pymeshub://` forwarding, custom window controls, and runtime crash recovery.
- `crates/lumon-runtime` - windowless versioned Rune runtime: shared app
  modules, snapshot/restore handoff, shell updater status, window actions and
  deep-link forwarding over the `lumon-protocol` pipes.
- `src/shell_identity.rs` - stable Windows AppUserModelID
  (`lat.pymeshub.desktop`) registered by the desktop and `lumon-shell` before
  any window opens; installer shortcuts carry the same ID so taskbar pins stay
  on the stable root launcher across updates instead of a `versions/<version>/`
  executable.
- `src/catalog.rs` - runtime catalog: live API catalog + local overlay
  (`set_live()` / `clear_live()` / `set_local()` / `products()` /
  `businesses()` / `business_base()` / `product_base()` / `revision()`),
  thread-local so state stays isolated per app/test thread. Production builds
  ship no bundled catalog; synthetic test fixtures are `#[cfg(test)]` only.
- `src/catalog_cache.rs` — disk cache for the live API catalog and remote
  media under `%APPDATA%\lumon-desktop\catalog-cache` (12-hour catalog TTL,
  8 MiB catalog cap, 2 MiB media cap, keyed by API base).
- `src/persistence.rs` — local prefs encode / load / autosave (theme, appearance,
  motion, map layer/detail/auto-fit/sync, user location, sort, business,
  favorites, onboarding, auto-update, `experimental_aurora`,
  `experimental_glass`, `experimental_metal`, `experimental_wow` (default true)
  and `developer_hud` (default false), local merchant products, agency name and
  local Fleet console records); skipped during `--snap` and `--script` runs.
- `src/palette.rs` — command palette (titlebar capsule “Comandos” + Ctrl K
  overlay, recent searches, groups, max 12 rows).
- `src/notifications.rs` — titlebar bell capsule with unread badge and the
  notifications popover panel.
- `src/chat.rs` — temporary customer↔courier chat panel (opens only with an
  active order) with quick reply templates and collapse.
- `src/onboarding.rs` - first-run welcome overlay with Rune aurora band +
  right-side wash/vector contours, liquid-metal brand orb, glass craft chip,
  numbered feature tiles, all five theme radios visible (Monocromo, Ultramar,
  Esmeralda, Atardecer, Violeta), appearance choices, plastic Esc/start
  materials and instant-apply footer hint.
- `src/settings.rs` - Ajustes: Tema and Color de acento dropdown buttons in the
  Estilo block (`settings-theme-dropdown`, `settings-accent-dropdown`; anchored
  `theme-dropdown-menu` / `accent-dropdown-menu` mounted at window root with
  `settings-dropdown-dismiss` outside-click layer), live Rune theme preview,
  appearance/motion, two
  columns (Actualizaciones + Perfil | Seguridad with Passkeys + Sesión with
  reset confirmations), Cifrado section (Fleet Node SQLCipher protection,
  status and actions via `fleet_node::*`), Mapa card (Estilo del mapa, Seguir a
  los couriers/Mover libremente, advanced Vista inicial/Actualizar posiciones,
  Tu ubicación), Atajos and Datos (dynamic version, MIT + NOTICE · código
  disponible, credits), Experimental (four-tile Rune Lab gallery + persisted
  aurora/glass/metal/wow toggles and reset), Desarrollador (persisted HUD
  toggle, version, renderer, theme, active layers, live token colour strip).
  Settings page sits over the ambient shell aurora with frosted cards and
  accent-soft nav pills/indicator rails.
- `src/merchant.rs` — Negocio owns a local business created from the signed-in
  account and manages the merchant operations console: catalog CRUD and runtime
  catalog sync, promotions CRUD, weekly hours, locations/pause/edit business,
  team roles, order stages, analytics, and their form modals.
- `src/merchant_ui.rs` — shared operations visual system (Negocio + Fleet
  console): page header, section bars, tonal cards, metric grid, badges,
  meta chips, info notes, buttons, fields, modal shell and the admin
  `toggle_switch`/`toggle_row` controls.
- `src/roles.rs` — Negocio panels (Panel summary, Pedidos, Productos,
  Clientes) and Courier admin deliveries panel.
- `src/agency.rs` — Courier admin agency dashboard bound to the signed-in
  Courier admin (`bind_owner`), editable agency name (synced to the Fleet Node
  public fleet profile) and node-only fleet map/roster/metrics. Panel uses a
  side-by-side map/detail layout with courier picker, 4 KPI tiles, shared
  marker descriptor/legend, 10-minute trail dots and attribution. Real couriers
  come exclusively from the Fleet Node after redeeming a one-time QR/code invite
  from an authenticated Lumon mobile app session; shifts, positions and metrics
  arrive through the configured node transport (OpenTunnel default on managed
  nodes). Without a node the Panel/Couriers views show honest "Sin servicio" /
  "Solo datos locales" states and never invent couriers, positions or metrics
  (no manual add, no sample fleet in product builds). Owns `AgencyState`, action
  guards/audit hooks, dashboard/roster permission gating and remove confirmation.
- `src/agency_ops.rs` — Courier admin Fleet console: node-only invitations
  (one-time invites with QR grid from `qrModules`, phone-app QR/code copy,
  memory-only token, read-only invite detail sheet), incidents (node create/
  triage or legacy local fallback, read-only consult sheet), Reports (LUMON
  order/delivery KPI card from Core + CSV reports copied to clipboard with
  formula-injection mitigation), and simplified Administración with disclosures
  (service/connection status + diagnostics, privacy-and-data cleanup with
  toggle-switched manual retention scopes and scoped purge, recent activity
  with virtualized audit list, session-only role preview). No `unsafe`.
- `src/fleet_node/` — modular Fleet Node bridge (`config`, `model`, `client`,
  `actions`, `managed`, `tests`): one-click managed local node
  (`activate_local`) auto-fetches LUMON API issuer metadata, generates local
  admin token/node/agency/port/DB/OpenTunnel config in the app config dir,
  spawns the bundled `fleet-node` sidecar (OpenTunnel default, profile
  `default`, route `fleet`), waits for `/healthz`, persists `fleet-node.json`
  and auto-starts on launch; env vars `LUMON_FLEET_NODE_URL`/
  `LUMON_FLEET_ADMIN_TOKEN` remain developer overrides. REST admin endpoints +
  blocking tungstenite WebSocket `/fleet/v1/admin/live` with
  `Authorization: Bearer` (never token-in-URL), background workers drained by
  `fleet_node::poll`, reconnect/error state, stale GPS threshold (120 s),
  selected-courier rolling 10-minute trail, fleet profile sync, Core order
  metrics fetch, invite QR helpers, courier revoke and memory-only secrets.
  No `unsafe`.
- `src/toasts.rs` — toast queue, poll, view.
- `src/icons.rs` — Lucide-geometry stroke icons + LUMON B3 Beacon mark.

### State — information architecture (v0.2)

Key `State` fields in `src/main.rs`:

- `business_view: Option<usize>` — open storefront business index; cleared by
  the storefront back control, sidebar navigation and profile switch.
- `chat_collapsed: bool` — temporary chat collapsed to give the marketplace
  full width; restored from the titlebar `chat-expand` capsule.
- `explore_filters_open`, `explore_price`, `explore_distance`,
  `explore_biz_query`, `explore_limit` — Explorar filter column and pagination
  (price bands 0 all / 1 < ₡2.000 / 2 ₡2.000–₡5.000 / 3 > ₡5.000; distance 0
  all / 1 ≤ 1 km / 2 ≤ 3 km; limit default 24).
- `storefront_query`, `storefront_category`, `storefront_limit` — storefront
  search, category chip (`0` = Todas) and pagination.
- `recent_searches: Vec<String>` — session-local recent queries (trimmed,
  deduplicated, newest first, max 6).
- `map_layer: MapLayer`, `map_detail: MapDetail`, `map_auto_fit: bool`,
  `map_sync_secs: u8` (5/8/20/0 manual), `map_advanced_open: bool` — map
  settings persisted by `persistence.rs`.
- `onboarding_more_themes: bool` — reveals Esmeralda/Atardecer/Violeta in the
  onboarding sheet.
- `disclosure: ui::Disclosure` — transient filters, product query/page and
  pending reset confirmation (`settings::Reset`).
- `merchant: merchant::MerchantState` — signed-in Negocio's local business,
  catalog products, drafts, map center/zoom and form state.
- `agency: agency::AgencyState` — owner-bound Courier admin agency name,
  selected courier, map center/zoom, local Fleet console state (`invites` /
  `invite_modal` / `invite_detail`, `incidents` / `incident_modal` /
  `incident_detail` / `incident_filter`, `audit`, session-only `role_view`,
  `retention`, persisted `retention_scope`, `diagnostics_last`,
  `confirm_modal`, `admin_*` disclosure flags and transient `now_epoch`).
  Product builds keep no manual courier/sample roster; legacy manual prefs are
  ignored on load. Courier admin nav: 0 Panel, 1 Couriers, 2 Entregas,
  3 Invitaciones, 4 Incidentes, 5 Reportes, 6 Administración, 7 Ajustes.
- `fleet: fleet_node::FleetState` — Fleet Node bridge config/status
  (`Disabled`/`Connecting`/`Online`/`Reconnecting`/`Error`), node couriers,
  metrics, incidents, invites and audit, selected member, trails (rolling
  10-minute samples), fleet profile, Core order metrics, live cursor/clock
  anchor, action state and the memory-only `created_invite` token/QR. Never
  persisted; absent config shows honest "Sin servicio" / "Solo datos locales"
  states with no fake metrics.
- `updater: updater::UpdaterState` — status (`Idle`/`Checking`/`Downloading`/
  `Ready`/`UpToDate`/`Error`), available info, verified prepared update,
  progress bytes, transient error and persisted `auto_check`. `update_available`
  becomes true when a verified update is ready (or via `LUMON_UPDATE_AVAILABLE`
  dev flag); `update_apply_pending` carries the accepted update through the
  transition until the helper is spawned.
- `swap_kind: Option<transition::SwapKind>` — update-only transition state.

## Commands

```sh
cargo run --release          # smooth 60 Hz build
cargo run                    # optimized dev profile
cargo test                   # headless interaction tests (fixtures)
rune dev / rune bundle       # with rune-cli installed
node scripts/release_manifest.mjs keygen         # maintainers: rotate signing key
```

Production builds ship no bundled catalog or demo scenes. Named scenes and
synthetic catalog/merchant/Fleet fixtures are `#[cfg(test)]` only and are
driven through Rune `Runtime` tests. The legacy perf script needs a catalog
fixture or live cached catalog; report any unrun check honestly.

## Source-available and contribution rules

- **Source-available, not open source**: MIT `LICENSE` + Anthropic/Claude usage
  restriction in `NOTICE.md`. Never call the project open-source; describe it as
  source-available. Contributions must be compatible with both.
- No secrets, tokens, personal data, internal hostnames, internal database or
  table or package names, or private infrastructure details in code, comments,
  docs, or commits.
- The update signing private key lives only in the GitHub Actions secret
  `UPDATE_SIGNING_KEY`; only the Ed25519 public key is embedded in
  `src/updater/verify.rs`. Never commit a private key or weaken
  manifest-signature/SHA-256 verification.
- Releases: push the release commit to `main`, wait for main CI, then push a
  `v*` tag matching `Cargo.toml`; `.github/workflows/release.yml` reuses the
  verified CI artifact, signs `manifest.json` into `manifest.sig`, and
  publishes immutable GitHub Release assets. Current version is 0.5.0.
- **Docs, credits and asset exclusion**: public credits live in
  `ACKNOWLEDGEMENTS.md` and `THIRD_PARTY_NOTICES.md` (referenced from Ajustes →
  Datos). Unverified project assets — catalog photos
  (`assets/photos/{products,businesses,categories}`), `assets/photos/landing-hero.webp`,
  `assets/media/*`, the B3 Beacon mark and app icons (`assets/icons/*`,
  `resources/windows/*`) — are excluded from public credits and are not
  redistributed until provenance/trademark is confirmed. Keep `DESIGN.md`,
  `AGENTS.md`, `CLAUDE.md` and both skill mirrors consistent with the current
  code and with those notices.
- **Skills mirrors**: `.claude/skills/<name>/SKILL.md` and
  `.agents/skills/<name>/SKILL.md` must remain byte-identical.
- `design/`, `docs/internal/`, `docs/private/` and `docs/UI-AUDIT.md` are
  git-ignored; public `docs/` (including `docs/archive/`) is tracked. The
  public design direction is `DESIGN.md`.
