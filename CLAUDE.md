# CLAUDE.md — Lumon Desktop

Lumon Desktop is a standalone open-source Rust desktop app for LUMON
(`github.com/otnel/lumon-desktop`), built with the Rune UI framework.

Read `AGENTS.md` and `DESIGN.md` first. This file is the fast operating map.

## Mandatory skills (load before code or UI changes)

1. `lumon-desktop-design` — `.claude/skills/lumon-desktop-design/SKILL.md`
   (mirrored in `.agents/skills/`)
2. `lumon-desktop-engineering` — `.claude/skills/lumon-desktop-engineering/SKILL.md`
   (mirrored in `.agents/skills/`)

## UI/UX standard

We are obsessively, professionally UI/UX-driven. Every change must be
commercial **and** operational, 60 Hz smooth, with Rune micro-interactions
that feel deliberate. Concrete rules live in `AGENTS.md` and `DESIGN.md`.

- Themes: Monochrome dark and white are the primary themes; Ultramar (`Color`),
  Esmeralda, Atardecer and Violeta are additional color themes. Appearance:
  Sistema / Claro / Oscuro in Ajustes.
- Layout: borderless titlebar, collapsible sidebar (~20%) on the canvas, two
  floating panels split ~40/40 only when the temporary customer↔courier chat
  has an active order, otherwise one panel.
- Cards are designed for their job: fixed rhythm, image first, 2-line name
  clamp, real price, business and category, clear hit area.
- Modals dismiss only on outside click, close button, or Escape.

## Modules

- `src/main.rs` — entry, `Role`, `State`, named scenes, photo setup,
  persistence wiring, poll hook, icon embedding, app icon.
- `src/view.rs` — titlebar (sidebar toggle, command capsule, notifications
  bell, cart), collapsible sidebar (Inicio, Explorar, Pedidos, Favoritos,
  Ajustes for Cliente), profile chip, floating panels, modal mounting, toasts.
- `src/theme.rs` — `ThemeStyle`, `Appearance`, `tokens(dark, style)`, type
  scale.
- `src/auth.rs` — local account auth: sign-in / register / email-code verify
  screens, role selection (Cliente, Courier admin, Negocio), salted
  PBKDF2-HMAC-SHA-256 password store, `session.txt`, local `email-outbox.txt`
  verification preview, sign-out cleanup and account popover.
- `src/home.rs` — Cliente marketplace home: compact bounded sections with
  "Ver todos", hero, global search mode with recent searches, location
  trigger, category rail, "Para ti" picks, bounded product grid with
  sort/favorites/quick-add, nearby businesses sorted by distance, Recientes,
  Favoritos panel, role landings.
- `src/explore.rs` — Explorar workspace: collapsible filter column
  (hierarchical categories, searchable business selector, price and distance
  bands, sort, Favoritos), active-filter chips, honest counts and incremental
  "Cargar más" pagination.
- `src/index.rs` — shared catalog index built once with `OnceLock`: categories
  sorted by count (`CategoryInfo` with `first_idx`/sector), one-based category
  product lists, per-business product lists, accent-folded search ranking
  (`search_products`) and user-location business/product distances +
  distance-sorted products.
- `src/storefront.rs` — dedicated business storefront page (`business_view`):
  banner and real metadata, storefront search and category chips, bounded
  product grid with load-more, back control restoring the previous section.
- `src/deals.rs` — "Para ti" picks derived from favorites and orders (honest
  catalog fallback without history) and the session-local "Vistos
  recientemente" strip (max 8, hidden when empty).
- `src/shop.rs` — product virtual window (options from the catalog), cart,
  checkout (pickup / express delivery, SINPE Móvil, cash, disabled card),
  review, confirmation, Pedidos panel.
- `src/location.rs` — user-entered location (label + lat/lng, Nominatim geocode,
  Windows OS-permission device location), haversine distance, OpenStreetMap
  panel with pins, location modal (no hardcoded zone presets).
- `src/cloud.rs` — user-location geocoding and Windows Geolocator permission
  request events.
- `src/onboarding.rs` — first-run welcome overlay with theme / appearance
  choices.
- `src/notifications.rs` — titlebar bell capsule with unread badge and the
  notifications popover panel.
- `src/chat.rs` — temporary customer↔courier chat panel (opens only with an
  active order) with quick reply templates.
- `src/transition.rs` — update-only transition (`SwapKind::Update`, 1.7 s
  state machine, `HotSwapCompositor` full-window WGSL restart sequence with
  blackout/particles, spherical glass lens, local blur/refraction/chromatic
  aberration/prismatic arc/leaks, inert backdrop effect slot); bottom-left
  update prompt (`update_available`) accept/dismiss + post-update notice;
  accepting a prepared update commits it after the lens settles and requests
  quit so the helper relaunches the new version; navigation, profile,
  storefront, theme and appearance changes never mask; transparent fallback
  and Reduce Motion instant cut.
- `src/updater/` — signed GitHub Releases updater (`manifest`, `verify`,
  `install`, `state`, `worker`, `tests`). Fetches `manifest.json` +
  `manifest.sig` from the latest release (`LUMON_UPDATE_MANIFEST_URL` /
  `LUMON_UPDATE_SIGNATURE_URL` dev overrides), verifies an embedded Ed25519
  public key (`ring`), compares semver, streams artifacts while checking
  SHA-256 + size, stages under `%LOCALAPPDATA%\Lumon\staging`, then installs
  `versions/<version>/` with `lumon-desktop.exe` + `fleet-node.exe`.
  `update-state.json` tracks current/previous/pending/attempts/confirmed;
  root launcher starts the active version; `--update-helper` relaunches after
  the old process exits; a version that crashes before confirming setup rolls
  back on next launch. `auto_check` is persisted; `LUMON_UPDATE_INSTALL_ROOT`
  overrides the install root for tests/dev. Never persists secrets or
  downloaded paths; no `unsafe`.
- `src/tracking.rs` — order tracking modal (status timeline, item summary,
  delivery, payment).
- `src/persistence.rs` — local prefs encode / load / autosave; skipped during
  `--snap` and `--script` runs.
- `src/palette.rs` — command palette (button + overlay).
- `src/roles.rs` — Negocio panels (Panel summary, Pedidos, Productos,
  Clientes) and Courier admin deliveries panel.
- `src/merchant.rs` — Negocio owns a local business created from the signed-in
  account and manages the merchant operations console: catalog CRUD and runtime
  catalog sync, promotions CRUD, weekly hours, locations/pause/edit business,
  team roles, order stages, analytics, and their form modals.
- `src/merchant_ui.rs` — shared operations visual system (Negocio + Fleet
  console): page header, section bars, tonal cards, metric grid, badges,
  meta chips, info notes, buttons, fields, modal shell and the admin
  `toggle_switch`/`toggle_row` controls.
- `src/agency.rs` — Courier admin agency dashboard bound to the signed-in
  Courier admin (`bind_owner`), editable agency name and node-only fleet
  map/roster/metrics. Real couriers come exclusively from the Fleet Node after
  redeeming a one-time QR/code invite from an authenticated Lumon mobile app
  session; shifts, positions and metrics arrive through the configured node transport (OpenTunnel when enabled). Without a
  node the Panel/Couriers views show honest "Sin servicio" / "Solo datos
  locales" states and never invent couriers, positions or metrics (no manual
  add, no sample fleet in product builds). Owns `AgencyState`, action
  guards/audit hooks, dashboard/roster permission gating and the remove
  confirmation hook.
- `src/agency_ops.rs` — Courier admin Fleet console: node-only invitations
  (one-time invites with QR grid from `qrModules`, phone-app QR/code copy and
  memory-only token), incidents (node create/triage or legacy local fallback),
  CSV reports copied to clipboard with formula-injection mitigation, and
  Administración (honest "Sin servicio" / "Solo datos locales" when
  unconfigured, real connecting/online/reconnecting/error status when
  configured, session-only `role_view` preview with `can(role, action)`
  guards, toggle-switched manual retention scopes that delete selected
  retained datasets on the Fleet Node or local store, diagnostics and audit).
  No `unsafe`.
- `src/fleet_node/` — modular Fleet Node bridge (`config`, `model`, `client`,
  `actions`, `managed`, `tests`): one-click managed local node
  (`activate_local`) auto-fetches LUMON API issuer metadata
  (`/fleet/v1/issuer`), generates local admin token/node/agency/port/DB config
  in the app config dir, spawns the bundled `fleet-node` sidecar, waits for
  `/healthz`, persists `fleet-node.json` and auto-starts on launch; env vars
  `LUMON_FLEET_NODE_URL`/`LUMON_FLEET_ADMIN_TOKEN` remain developer overrides.
  reqwest REST admin endpoints + blocking tungstenite WebSocket
  `/fleet/v1/admin/live` with `Authorization: Bearer` (never token-in-URL),
  background workers drained by `fleet_node::poll`, reconnect/error state,
  stale GPS threshold (120 s), invite QR helpers, and memory-only secrets.
  No `unsafe`.
- `src/auth.rs` / `src/settings.rs` lifecycle — Courier admin sign-in resets
  `role_view` to Propietario and closes Fleet modals; profile switch,
  sign-out and "Borrar datos de sesión" reset `role_view`/clear any in-memory
  invite secret and close invite/incident/confirm modals; settings dirty flags
  cover the persisted Fleet records and open modals.
- `src/catalog.rs` — bundled snapshot constants (`SNAPSHOT_BUSINESSES`,
  `SNAPSHOT_PRODUCTS`, never hand-edit) plus the runtime overlay
  (`products()` / `businesses()` / `set_local()` / `revision()`); the overlay is
  thread-local so the unified catalog stays isolated per app/test thread.
- `src/index.rs` — catalog index rebuilt lazily whenever the runtime catalog
  revision changes.
- `src/settings.rs` — Ajustes: theme, appearance, Updates card (current
  version, check button, download progress, auto-update toggle), profile,
  session, shortcuts, data attribution.
- `src/auth.rs` — auth overlay and local fallback accounts (headless/tests),
  email-code verification, PBKDF2 password digests, role-bound session
  persistence, sign-out cleanup and blocking auth overlay.
- `src/cloud.rs` — Cloudflare Worker client (`https://api.pymeshub.lat`,
  `LUMON_API_URL` override): reqwest + rustls blocking HTTP on worker threads,
  Better Auth email/password/sign-up/verify/resend/sign-out, `users.me` role
  resolution, Google OAuth deep link (`pymeshub://auth/google`), Apple/passkey
  browser handoff (`pymeshub://auth/desktop?ticket=…` exchanged at
  `/auth/desktop/exchange`) and passkey capability probe. Worker polling drains
  results; bearer token is stored outside the repo in the config directory.
  `LUMON_WEB_URL` overrides the public site origin (`https://lumon.sh`).
- `src/toasts.rs` — toast queue, poll, view.
- `src/photos.rs` — `ImageCache` loading for hero, map and catalog photos.
- `src/catalog.rs` — generated catalog snapshot (never hand-edit).
- `src/icons.rs` — Lucide-geometry stroke icons + LUMON B3 Beacon mark.
- `src/view.rs` uses pre-rotated Beacon paths (canonical geometry is rotated
  180° about 256,256; do not drop it).

### State — information architecture (v0.2)

New `State` fields in `src/main.rs` for the scale-ready marketplace:

- `business_view: Option<usize>` — open storefront business index; cleared by
  the storefront back control, sidebar navigation and profile switch.
- `chat_collapsed: bool` — temporary chat collapsed to give the marketplace
  full width; restored from the titlebar `chat-expand` capsule.
- `explore_filters_open: bool` — Explorar filter column visibility.
- `explore_price: usize` — price band (0 all, 1 < ₡2.000, 2 ₡2.000–₡5.000,
  3 > ₡5.000).
- `explore_distance: usize` — distance band (0 all, 1 ≤ 1 km, 2 ≤ 3 km).
- `explore_biz_query: TextEdit` — Explorar business selector search.
- `explore_limit: usize` — incremental page size (default 24, "Cargar más").
- `storefront_query: TextEdit`, `storefront_category: usize` — storefront
  search and category chip (`0` = Todas).
- `recent_searches: Vec<String>` — session-local recent queries (trimmed,
  deduplicated, newest first, max 6).
- `merchant: merchant::MerchantState` — signed-in Negocio's local business
  (`local_businesses`, owner email), local catalog products for each business
  (name, description, category, price, availability), business setup draft and
  open product form draft.
- `agency: agency::AgencyState` — owner-bound Courier admin agency name,
  selected courier, rename draft, local Fleet console state (`invites` /
  `invite_modal`, `incidents` / `incident_modal` / `incident_filter`, `audit`,
  session-only `role_view`, `retention`, persisted `retention_scope` toggles
  for manual purge, `diagnostics_last`, `confirm_modal` and transient
  `now_epoch`). Product builds keep no manual courier/sample roster; legacy
  manual prefs are ignored on load. Courier admin nav indexes: 0 Panel,
  1 Couriers, 2 Entregas, 3 Invitaciones, 4 Incidentes, 5 Reportes,
  6 Administración, 7 Ajustes.
- `fleet: fleet_node::FleetState` — Fleet Node bridge config/status
  (`Disabled`/`Connecting`/`Online`/`Reconnecting`/`Error`), node couriers,
  metrics, incidents, invites and audit, selected member, live cursor/clock
  anchor, action state and the memory-only `created_invite` token/QR. Never
  persisted; absent env vars show honest "Sin servicio" / "Solo datos
  locales" states with no fake metrics.
- `updater: updater::UpdaterState` — status (`Idle`/`Checking`/`Downloading`/
  `Ready`/`UpToDate`/`Error`), available info, verified prepared update,
  progress bytes, transient error and persisted `auto_check`. `update_available`
  becomes true when a verified update is ready (or via `LUMON_UPDATE_AVAILABLE`
  dev flag); `update_apply_pending` carries the accepted update through the
  transition until the helper is spawned.

## Commands

```sh
cargo run --release          # smooth 60 Hz build
cargo run                    # optimized dev profile
cargo test                   # headless interaction tests
cargo run -- --snap out.png --theme dark --scene product
cargo run -- --script scripts/perf-scroll.json   # scripted scroll/nav timings
rune dev / rune bundle       # with rune-cli installed
node scripts/release_manifest.mjs keygen         # maintainers: rotate signing key
```

The perf script must report `over budget 0` (details in `scripts/README.md`).
Scenes: `chat`, `courier`, `merchant`, `location`, `product`, `cart`,
`payment`, `palette`, `onboarding`, `explore`, `notifications`, `tracking`,
`done`, `recent`, `color-dark`, `color-light`, `mono-dark`, `mono-light`,
`hero-1`, `hero-2`, `settings`, `favorites`, `update`, `signin`, `signup`,
`verify`, plus the v0.2 discovery scenes `storefront`, `search`,
`explore-filters`, `chat-collapsed`, `courier-admin` (no-service shell),
`courier-invitations`, `courier-incidents`, `courier-reports`,
`courier-administration`, `merchant-setup`, `merchant-catalog`,
`merchant-promos`, `merchant-hours`, `merchant-locations`, `merchant-team`,
`merchant-analytics` and `signin-cloud`.

## Open-source rules

- No secrets, tokens, personal data, internal hostnames, or private system
  references in code, comments, docs, or commits. The update signing private
  key lives only in the GitHub Actions secret `UPDATE_SIGNING_KEY`; only the
  Ed25519 public key is embedded in `src/updater/verify.rs`. Never commit a
  private key or weaken manifest-signature/SHA-256 verification.
- Releases: push a `v*` tag matching `Cargo.toml`; `.github/workflows/release.yml`
  builds desktop + `fleet-node`, signs `manifest.json` with `manifest.sig`, and
  publishes immutable GitHub Release assets.
- License: MIT (`LICENSE`) plus the Anthropic/Claude usage restriction in
  `NOTICE.md`. Contributions must be compatible with that notice.
- `design/`, `docs/` and local scratch are git-ignored; the public design
  direction is `DESIGN.md`.
