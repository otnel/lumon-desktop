# Changelog

All notable changes to Lumon Desktop are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
semantic versioning.

## [Unreleased]

### Fixed — Delivery and platform service fee

- **Local checkout fees (`src/shop.rs`, `src/tracking.rs`)** — removed the false free-delivery claim and zero fee. Local/offline delivery now charges `₡1.500` and every order charges the fixed `₡150` LUMON platform service fee. Review, confirmation and tracking show `Subtotal`, `Envío`, `Servicio de plataforma` and `Total`; local orders store both `fee` and `service_fee`. Removed the unused `Envío ₡0` promo badge helper. Online mobile/API checkout continues to use the business/road delivery quote plus the platform fee.
- **Cliente odometer strips (`src/home.rs`, `src/deals.rs`)** — slow, user-pausable odometer glide now also drives `Para ti`, `Vistos recientemente` and `Vuelve a pedir` horizontal product rows, not only the nearby-business strip.

### Changed — Quiet Interface UI polish

- **Shared primitives** — added `src/ui.rs` (quiet section header, count caption, focus helpers, quiet action, empty block) and `src/marketplace_ui.rs` (single product card + business card) reused by Home, Explorar, Storefront and Favoritos.
- **Cliente Home** — search/location first, quieter hero without decorative glow/eyebrows/counter/overlay tags, clean section titles without accent bars or count capsules, decluttered product cards (no repeated `Envío ₡0`/options overlays), single-metadata business cards, quieter Favoritos empty state and selected sort pills.
- **Explorar / Storefront** — duplicate result footer removed, auto-fill grid, active filter chips only when the filter column is collapsed, cleaner product rows, shared storefront card, single-line banner metadata and shorter helpers.
- **Commerce / overlays** — removed `PASO n DE 4` and duplicate confirmation/tracking status copy, flattened product description surface, shortened cart/payment/chat/notifications/auth/location/onboarding/palette copy and helpers, removed chat info banner; honest labels, keys and disabled states preserved.
- **Settings / Auth** — removed duplicate settings theme caption, compact theme swatches, distinct reset labels (`Filtros` / `Preferencias`), shorter update toggle copy, full OSM attribution; shorter auth subtitles/footer/verification copy.
- **Operations** — `merchant_ui::page_header` no longer renders duplicate eyebrows, `roles::section_header` is quiet, KPI labels render sentence case, Administration node rows are compact label/value rows with divider hairlines, duplicate Negocio shortcut deck removed, long merchant/Fleet helper copy trimmed while preserving permission guards, denied states, retention and invite/QR safety.
- **Shell** — stronger Mono active nav state, focus rings on sidebar/profile/titlebar controls, unified 30 px titlebar controls with 10 px radius, 16 px popovers, panel padding 18 and nav height 36.
- **Theme swatches / business rail** — fixed selected theme check overflowing its card edge and kept full labels visible; Negocio business picker is now a horizontal slot-roller rail with wheel scrolling, mandatory x-snap, center alignment, edge fades and selection auto-centering for large lists.
- **Docs** — `DESIGN.md` and mirrored design skill describe Quiet Interface; tests: 154 passing, 1 ignored.

### Added — Signed GitHub Releases updater

- **Updater module (`src/updater/`)** — background checks against
  `releases/latest/download/manifest.json` + `manifest.sig`; Ed25519 signature
  verification with an embedded public key (`ring`), semver comparison, capped
  downloads with progress events, per-artifact SHA-256 + exact-size validation,
  and staging under `%LOCALAPPDATA%\Lumon\staging`. Manifest/artifact URLs must
  be HTTPS (loopback HTTP only for local tests). Environment overrides for
  development/tests: `LUMON_UPDATE_MANIFEST_URL`, `LUMON_UPDATE_SIGNATURE_URL`,
  `LUMON_UPDATE_INSTALL_ROOT`.
- **Safe install and rollback** — verified versions activate into
  `versions/<version>/` with both `lumon-desktop.exe` and `fleet-node.exe`; a
  root launcher reads `update-state.json` and starts the active version. A
  helper relaunches the new executable after the old process exits. The new
  version records an attempt at startup and confirms after setup; if it crashes
  before confirming, the next launch rolls back to the previous version. Config,
  SQLite DBs and sessions stay in their user directories untouched.
- **UI** — bottom-left prompt now shows the ready version; accepting plays the
  lens sequence, commits the update and quits into the helper. **Ajustes →
  Actualizaciones** shows current version, status/error, download progress,
  manual **Buscar**, **Reiniciar** when ready, and a persisted **Actualizaciones
  automáticas** toggle (6-hour interval; also checks at launch). Sidebar and
  data-card versions now come from `CARGO_PKG_VERSION` instead of hardcoded
  `v0.1.0`.
- **Release pipeline** — `.github/workflows/release.yml` builds desktop +
  `fleet-node` on `v*` tags, verifies the tag matches `Cargo.toml`, writes and
  signs the manifest via `scripts/release_manifest.mjs`, and publishes immutable
  GitHub Release assets. Signing private key lives only in the
  `UPDATE_SIGNING_KEY` GitHub Actions secret; only the public key is embedded.
- **Tests** — 154 passing, 1 ignored. Added semver/manifest validation,
  Ed25519 round-trip/tamper rejection, SHA-256 vector, staging/commit success and
  tamper rejection, launcher rollback/preference, bad-signature early failure,
  and an end-to-end local HTTP fixture (signed manifest → download → verify →
  commit), plus persistence round-trip for `auto_update` and prepared-update
  accept state (normal + Reduce Motion).

### Added — One-click managed Fleet Node + LUMON API identity

- **LUMON API Fleet identity issuer (`packages/trpc-api`)** — new public `GET /fleet/v1/issuer` + `GET /fleet/v1/jwks`, authenticated verified-courier `POST /fleet/v1/credential` signing short-lived ES256 `fleet-courier-v1` JWS (DPoP `cnf.jkt`, pairwise sub, verification epoch, scopes) with Worker secrets `FLEET_CREDENTIAL_PRIVATE_JWK`/`FLEET_PAIRWISE_SECRET`; `courier_profile.fleet_verification_epoch` migration + bump trigger; tests.
- **Desktop one-click Fleet Node (`src/fleet_node/managed.rs`)** — Administration and Panel show **Activar Fleet Node**; desktop fetches LUMON issuer metadata, auto-generates local admin token/node/agency/port/DB config in app config dir, spawns bundled `fleet-node` sidecar, waits for health, persists `fleet-node.json` and auto-starts on later launches. Env vars remain developer-only overrides. Errors shown inline; no fake identity/metrics.
- **Sidecar packaging** — release build places `fleet-node(.exe)` next to `lumon-desktop(.exe)`; dev search includes `fleet/target/{debug,release}`.
- **Copy/UX** — admin/panel no-service copy explains one-click activation instead of env vars.

### Changed — User-entered location (no hardcoded zones)

- **Removed hardcoded zones** — Centro de Limón, Limoncito and Barrio Quinto removed from `location::ZONES` and all UI/query paths. `State.zone: usize` replaced by `State.user_location: Option<location::UserLocation>` (label + lat/lng) plus `location_draft`; legacy `zone=` prefs are ignored.
- **Location modal is user input** — map + address/place input, lat/lng inputs, "Buscar dirección" (Nominatim geocode) and "Usar mi ubicación" (Windows OS permission via WinRT `Geolocator.RequestAccessAsync`; denied/unavailable shown inline). Validate label + coordinates before applying; no preset pills.
- **Courier admin can change location** — Administración includes "Ubicación de la agencia" with `user-location-change`; the location modal now mounts for Cliente and Courier admin.
- **Distances and displays** — home/Explorar/storefront/checkout use haversine distance to the user's entered point (infinity / "Sin ubicación" when unset); checkout shows the location row; catalogue index no longer caches per-zone distance orders. Home top pill shows the user label or "Elegir ubicación".
- **Docs/comments** — updated for user-entered location and OS location permission.

### Changed — Courier admin real fleet, minimal Administration, manual retention

- **Node-only Panel metrics (`src/agency.rs`)** — removed manual courier add, sample fleet actions and local synthetic positions/metrics from product builds. Panel shows KPIs/map/detail only from Fleet Node couriers linked through real invites; shifts, positions and metrics arrive through the configured node transport (OpenTunnel when enabled) while the courier works. Without Fleet Node the panel and Couriers views show polished "Sin servicio" / "Solo datos locales" states with no actions or invented data. Legacy manual courier/sample prefs are ignored on load and no longer written.
- **Real phone-authenticated invites (`src/agency_ops.rs`)** — no local pre-invitation form or manual courier add. Couriers join only when an authenticated Lumon mobile session redeems a Fleet Node one-time invite via QR or code. The created-invite card now instructs the phone app flow and offers "Copiar código"; invite creation requires a configured/online Fleet Node.
- **Administration polish + toggle switches (`src/merchant_ui.rs`, `src/agency_ops.rs`)** — new minimal `toggle_switch`/`toggle_row` primitives; Administration header status badges, compact wrapped permission matrix, tighter card rhythm and persisted retention-scope toggles (`agency-retention-scope-*`; six scopes in node mode, the three local scopes in fallback so the confirmation never lists datasets the local purge cannot delete). Toggling records a local audit policy event.
- **Manual deletion of retained data (`src/agency_ops.rs`, `fleet/crates/fleet-protocol`, `fleet/crates/fleet-node`)** — admin can select retained datasets and immediately delete them. Fleet Node `POST /fleet/v1/admin/retention/apply` now accepts optional `scopes` (`locations`, `sessions`, `replays`, `idempotency`, `invites`, `events`, `audit`, `incidents`; sparse objects only select named scopes, omitting `scopes` keeps the legacy full sweep, unknown keys and all-false are rejected). Sessions revoked older than the retention window are now purged even before natural expiry; audit/event payloads record the admin actor and selected scopes; pending confirmations stay open with a persistent error until the node responds. Desktop sends the selected scope and local fallback honors audit/incidents/invites toggles.
- **Hardening from review** — Fleet Node audit fetch pages past the first 200 rows so manual purge events stay visible; a slow REST refresh no longer suppresses/overwrites newer WS state (live revision triggers an immediate follow-up); clearing session data while invite creation is in flight drops the late token; created-invite status follows consume/revoke/expiry and hides the code/QR once inactive; the pairing code is shown ungrouped so manual entry matches the raw invite token; fleet Config and secret-bearing DTO/outcome Debug output is redacted; OpenTunnel wording qualifies that it is the optional node transport (direct remains the default).
- **Docs** — updated `CLAUDE.md`, `AGENTS.md`, `DESIGN.md` and `README.md` for node-only metrics, real invite-only couriers, toggle-based Administration and scoped manual retention.

### Fixed — authentication attempts

- **Auth form Enter key (`src/auth.rs`)** — pressing Enter in any auth field called the local-store `submit` instead of the cloud-aware `submit_primary`, so the first attempt against a cloud account failed with "Correo o contraseña incorrectos." and only clicking the button worked. All auth field submits now go through `submit_active` (cloud when configured, local fallback otherwise).

### Fixed — registration information

- **Registration contract (`src/auth.rs`, `src/auth_validate.rs`, `src/cloud.rs`)** — sign-up now asks the same information as Core and mobile: primer nombre, segundo nombre opcional, primer apellido, segundo apellido, correo con TLD delegado, contraseña de al menos 12 caracteres + confirmación, cédula costarricense válida, perfil, edad, términos y autorización de privacidad. Payload sends `name` + `firstName`/`middleName`/`lastName`/`secondLastName`, `cedula`, `identityOnboardingRequired: true`, `accountType` and consent flags.

### Added — Fleet Node integration + Courier admin Fleet console

- **Real Fleet Node bridge (`src/fleet_node/`, `fleet-protocol` + `tungstenite`)** — when `LUMON_FLEET_NODE_URL` and `LUMON_FLEET_ADMIN_TOKEN` are set, interactive launches connect via background workers to the self-hosted Fleet Node (`fleet/`): REST admin endpoints for capabilities, couriers, metrics, incidents, invites and audit, plus the `/fleet/v1/admin/live` WebSocket with `Authorization: Bearer` (token never in URL, never persisted/logged, redacted from debug config). Poll drains snapshots/deltas/heartbeats, applies live location/incident updates, auto-refreshes REST collections, reconnects with bounded backoff, and reports honest Connecting / Online / Reconnecting / Error states. Without both env vars the app makes no Fleet network call and keeps the local fallback labelled "Sin servicio" / "Solo datos locales".
- **Node-sourced Courier admin UI (`src/agency.rs`)** — dashboard KPIs/map/roster/detail use node couriers and metrics; GPS older than 120 s or disconnected positions render as "Sin señal" with timestamps and are never drawn as current pins. Without a node the panel shows an honest no-service state (no local metrics or manual couriers).
- **Invitaciones** — node-only creation calls `POST /admin/invites`, displays the returned `qrModules` as a real Rune block grid with tokenized colors, one-time warning, joinUrl/code clipboard copy and "Descartar token" (token/QR only in memory), and list/revoke use the node endpoints. References stay ≤40 chars and reject email/phone-looking aliases; there are no local pre-invitation records in the UI.
- **Incidentes** — local fallback Open → Review → Resolved; in node mode creation posts `AdminIncidentCreateRequest` and triage uses `PATCH /admin/incidents/{id}` (acknowledge / in_progress / resolve with audit reason / dismiss / reopen) with honest offline/error handling.
- **Reportes** — fleet, incident and audit CSV (local or node columns) copied to the clipboard (`tx.copy`); every cell quoted, quotes doubled and formula-injection prefixes neutralized for any leading Unicode whitespace before `=`, `+`, `-`, `@`, tab or CR; column summaries exactly match the active CSV headers; row counts use singular/plural labels; no lat/lng columns, disk write or remote export.
- **Administración** — node status reflects real bridge state (Disabled/Connecting/Online/Reconnecting/Error with error detail), session-only permission preview (`role_view`) with Rust-level `can(role, action)` guards, toggle-scoped manual retention purge (Fleet Node scoped `POST /admin/retention/apply` or local policy), diagnostics and local 256-event or node audit feed.
- **Persistence (`src/persistence.rs`)** — deterministic local keys (`agency_invite*`, `agency_incident*`, `agency_audit*`, `agency_retention`, `agency_retention_scope`, `agency_diagnostics`) with sanitization, caps and id sequences; node data, admin token and invite token/QR are never persisted. Old manual courier/sample keys are ignored; other old prefs load with defaults.
- **Lifecycle and verification fixes** — idle invite expiry returns a bounded redraw wake/change from `agency::advance`; audit reason validation and truncation share `MAX_REASON_CHARS`; `role_view` resets on profile switch/sign-in/sign-out/Ajustes session clear and is covered by session dirty flags; selected pills use `accent_soft` + `accent_text` + hairline; invite secret cleared on role switch/sign-out/session clear.
- **Scenes and tests** — new scenes `courier-invitations`, `courier-incidents`, `courier-reports`, `courier-administration` plus headless tests for node status states, node response/QR mapping, stale GPS, offline blocking, QR/copy UI, all eight verification gaps, persistence and lifecycle. `cargo test`: 129 passing, 1 ignored (live production probe); perf script `over budget 0`.

### Fixed — social and passkey authentication

- **Google return** — interactive launches now register the `pymeshub` URL scheme for the running executable (`register_url_scheme`), so the browser's `pymeshub://auth/google` return reaches `on_open_url` and completes the existing ticket exchange on Windows.
- **Apple** — replaced the dead native-sheet message with the public site's Better Auth Apple OAuth flow: the desktop calls `/auth/desktop/start` through the browser, the Worker's `/auth/desktop/handoff` turns the first-party web session into a one-time attempt-bound ticket, and `pymeshub://auth/desktop?ticket=…` exchanges it at `/auth/desktop/exchange` for a normal bearer session.
- **Passkey** — `Iniciar con Passkey` opens the public site's sign-in page on the WebAuthn RP host (`lumon.sh`) so Windows Hello / passkey prompt completes the ceremony; it returns through the same ticket handoff. Signed-in accounts get **Passkeys y seguridad** (`account-passkeys`) in the account popover to create/list/manage passkeys in the browser (backend already reports passkey enabled with RP `lumon.sh`).
- **Cloud Worker handoff** — added `desktop-auth.ts` and `/auth/desktop/start|handoff|exchange` routes to the API Worker; tickets live in D1 `verification` for two minutes, bind the 256-bit attempt secret, and are single-use. No secrets or tokens are placed in URLs.
- **Tests** — desktop suite 96 passing (+ desktop handoff parser coverage); Worker typecheck and Apple/passkey auth tests pass; live `/auth/desktop/start|handoff|exchange` probes verified.

### Changed — Color theme refinement

- **Color palette (`src/theme.rs`)** — deeper ink-navy dark ladder (`#070B16` canvas → `#10172A` panel → `#18223A` control → `#243457` control_strong) with stronger hairline/border separation, brighter `#C2CEFF` accent text, richer Electric Ultramarine soft tint and clearer success/warning/danger/info tones. Light Color moved to a crisper cool canvas (`#EEF2FA`) with cleaner control steps, darker semantic tones and a stronger accent text `#2F53DD`. Token set and semantic rules unchanged; Monochrome untouched.
- **New colourways** — added `Emerald` (Esmeralda, mint/forest), `Sunset` (Atardecer, coral/terracotta) and `Violet` (Violeta) styles with dark + light token ladders. Ajustes now shows five swatch cards (`theme-mono`, `theme-color`, `theme-emerald`, `theme-sunset`, `theme-violet`), onboarding exposes compact theme pills, the command palette cycles through all styles, and persistence stores/reads `emerald`, `sunset`, `violet` (plus Spanish aliases). New snapshot scenes: `emerald-dark/light`, `sunset-dark/light`, `violet-dark/light`.

### Changed — merchant console visual refresh

- **Merchant UI system (`src/merchant_ui.rs`)** — shared Negocio primitives: 22 px page rhythm, 16 px radius-16 tonal cards, one product-title page header per screen, quieter section bars, `STAT` metric grid, semantic status chips, meta chips, info notes, hairline dividers, 44/38/34 px buttons and 42 px fields with consistent focus rings. Accent is limited to primary CTA, selection, active state and focus; zero shadows/glass/neon.
- **Negocio screens** — Panel now has a 176 px hero banner with status/actions, business switcher pills, 4+3 quick-action deck and responsive catalog/orders workspace split; Pedidos unifies local/cloud order cards with a 4-column stage stepper and line prices; Productos uses photo-first catalog cards, local product cards with metadata chips and an action footer; Promociones/Equipo are card grids; Horario is one weekly schedule card with divider-separated rows; Ubicaciones has a cover/profile card with real metadata grid and map card; Analíticas adds ranked revenue bars; Clientes gets a rating hero card. Modals use a shared icon/eyebrow header with scrollable body and footer divider. Existing keys, handlers, data and honest empty states are preserved.

### Changed — merchant data loaded from Cloudflare API

- **Negocio remote load** — after sign-in/startup with a Negocio session, `cloud.rs` loads `business.myBusinesses`, `business.settings`, `business.staff`, `products.list`, `products.merchantCategories`, `promotions.list`, `reviews.listForBusiness` and `orders.queue` from the Worker and maps them into State: real business identity/address/zone/rating/hours/status, API catalog products, merchant categories, promotions, weekly hours, team roster, online orders (Pedidos + Panel preview), reviews (Clientes) and API order totals (Analíticas). Hardcoded Negocio fallback remains only for headless scenes/tests and offline local mode.
- **Remote images + real map** — API business/product image URLs are downloaded off-thread and loaded into `Photos` remote cache (`catalog::business_image_url` / `product_image_url`). The OSM map now fetches real raster tiles around `location::map_focus` (Negocio uses real business lat/lng from `business.settings`), projects pins with Web Mercator, and keeps the bundled Limón raster only as offline/headless fallback. Business coordinates use the API lat/lng instead of zone-offset mock positions.
- **Real business location configuration** — removed the hardcoded delivery-zone picker from business setup/edit. Negocio configures a real address (Nominatim search) or lat/lng, previews the real OSM map, and saves via `cloud::push_business_update` (`business.update`) for cloud-loaded businesses. LocalBusiness persists real lat/lng and image URL; the map focus follows the draft coordinates while configuring.
- **Interactive map** — dragging pans the OSM tile map live with a continuously updated center (no snap-back) and incrementally fetches only missing tiles with a one-tile prefetch margin, +/− controls zoom 11–18, Ctrl+scroll over the map zooms in/out without scrolling the panel, and click/tap in setup/edit converts local map coordinates to lat/lng and fills the business location fields. Removed generic white snapshot business pins; only one focus marker (panel fill + accent ring/dot) remains. Removed the pulsing zone ring and the moving white map sheen so the map stays static except for user pan/zoom/pick.

### Added — Cloudflare backend auth bridge

- **Worker client (`src/cloud.rs`)** — connects interactive launches to `https://api.pymeshub.lat` (`LUMON_API_URL` override) using reqwest + rustls on worker threads with UI-thread polling. Supports Better Auth email/password sign-in, registration with name/age/terms consent and account role mapping (`customer` / `business` / `courier`), 6-digit email verification/resend, session bearer storage in the config directory, `users.me` role resolution, sign-out and a live `catalog.feed` connectivity probe. Headless snapshots/tests keep deterministic local auth.
- **Auth methods** — auth dialog exposes `Continuar con Google` (OAuth start + `pymeshub://auth/google` deep link and attempt/ticket exchange; `pymeshub` scheme registered for desktop with single-instance URL handoff), `Continuar con Apple` (public-site Apple OAuth handoff) and `Iniciar con Passkey` (public-site passkey/Windows Hello sign-in handoff). Account popover shows server connection status and **Passkeys y seguridad** for browser passkey management.
- **Dependencies** — added `reqwest` (blocking/json/rustls-no-provider), `rustls` (ring) and `serde_json`; no unsafe code added.

### Added — merchant operations console

- **Negocio profile expansion (`src/merchant.rs`, `src/roles.rs`, `src/view.rs`)** — sidebar now mirrors the web/mobile merchant console: Panel, Pedidos, Productos, Promociones, Clientes, Horario, Ubicaciones, Equipo, Analíticas, Ajustes.
- **Productos / categorías** — local product form adds SKU, inventory tracking, stock, featured and availability; sold-out tracked products are hidden from the public runtime catalog. Local category manager supports create/rename/delete with automatic reassignment to Varios.
- **Promociones** — local coupon CRUD with code validation, percent/fixed/free-delivery kinds, minimum order, active/paused toggle and modal form.
- **Pedidos** — stage tabs (Todos/Nuevos/Preparando/Listos/Entregados), stage-aware timeline and advance action per order.
- **Horario** — seven weekday rows with open toggle, opening/closing time modal and validation.
- **Ubicaciones** — business identity card, pause/resume orders, edit business modal (name/category/address/zone) and OSM map.
- **Equipo** — local team roster with roles (Propietario/Gerente/Personal), active toggle, remove and add modal.
- **Analíticas** — real session KPIs (orders, revenue, average ticket, local catalog/promos/open days) and top-selling products.
- **Clientes/Reseñas** — session KPIs plus real rating summary card; no invented reviews.
- **Persistence** — local business paused flag, promotions, weekly hours, team and order stages round-trip through the prefs file. New scenes: `merchant-promos`, `merchant-hours`, `merchant-locations`, `merchant-team`, `merchant-analytics`.

### Added — merchant and courier agency profiles

- **Negocio profile (`src/merchant.rs`, `src/roles.rs`, `src/catalog.rs`, `src/index.rs`)** — signed-in Negocio accounts create and own their own business (name, category, address, zone) and manage its editable local catalog with inline validation; wired Panel, Pedidos, Productos, Clientes and Ajustes sections. Owned businesses and available local products are synced into the runtime catalog (with dynamic index rebuilds), so Cliente can discover and buy them through home, Explorar, storefront, search, product window, cart and checkout. Local businesses/products persist in the prefs file.
- **Courier admin profile (`src/agency.rs`)** — agency-scoped dashboard bound to the signed-in Courier admin account (another account starts a clean agency), editable agency name, fleet KPIs (active, busy, accepted offers + acceptance rate, completed deliveries + pending), a live OpenStreetMap map of active couriers refreshed every 5 minutes (manual refresh included; mandatory OSM attribution), courier roster, add-courier modal, per-courier metrics (presence, offers accepted/denied/pending, acceptance rate, completed deliveries) with local presence and manual offer/delivery recording and wired Panel / Couriers / Entregas / Ajustes sections. Default roster is empty; an explicit "Datos de ejemplo" action loads a labelled sample fleet.
- **Persistence (`src/persistence.rs`)** — merchant local businesses, products, agency owner/name/sample flag and courier roster round-trip through the local prefs file with sanitization and clamping.
- **Scenes and tests** — `courier-admin`, `merchant-setup` and `merchant-catalog` scenes; 85 headless tests covering ownership, Client purchase of local merchant products, product CRUD, nav wiring, 5-minute refresh, validation, metrics, agency ownership scoping and persistence round-trip.

### Added — local accounts and verification

- **Authentication (`src/auth.rs`)** — centered auth dialog with sign-in, account registration and email-code verification. Accounts are stored locally in `accounts.txt`; passwords use salted PBKDF2-HMAC-SHA-256 and are never stored or persisted in the clear.
- **Verification email flow** — registration generates a 6-digit code, writes the verification message to `email-outbox.txt` (local-only transport; no backend/SMTP credentials in the repo), and shows the code as a labeled local delivery preview. Resend and back-to-sign-in actions included.
- **Role-bound profiles** — registration selects Cliente, Courier admin or Negocio; verification starts a session bound to that role (`session.txt`), signed-in profile chip opens the account popover, and Sign out clears protected UI/session data and returns to auth. Pre-auth/headless scenes keep deterministic profile scenes.
- **Tests** — 77 headless interaction/unit tests (auth registration, verification, outbox, password hashing, wrong-password/unverified paths, role sessions, account popover and auth screens).

### Added — update prompt and transition

- **`src/transition.rs`** — a Rune `Compositor` runs the full 1.7 s update sequence: “Reiniciando…” prompt frame, near-black canvas with subtle origin glow and particles, expanding spherical glass lens with local blur/refraction/chromatic aberration/prismatic arc and perimeter leaks, then a sharp spatial reveal. Only the new frame is transformed after blackout, so there is no crossfade ghosting or duplicated checkout/tracking content. Shell navigation, profile changes, storefront open/back, theme and appearance changes apply immediately with no mask. The compositor captures the composed frame through a full-window inert `El::effect` backdrop slot, compiles the pipeline on a worker through `Frame::gpu_handle` with Rune's pipeline cache, and falls back to Rune's default pass until ready.
- **Instant fallback and accessibility** — transparent `effect_fallback` gives CPU/no-GPU frames an instant cut; the update cuts under Reduce Motion (`Cx::is_reduced_motion` or the user override) and still shows the notice. State applies immediately and is never persisted.
- **Update prompt + notice** — when an update is available (`State::update_available`, set by the update-service hook or `LUMON_UPDATE_AVAILABLE=1` for dev), a bottom-left card reads “Actualización lista / Tus sesiones siguen activas mientras LUMON se reinicia.” with **Reiniciar** / **Después**; accepting runs the lens sequence and then shows “Interfaz actualizada / Tu sesión sigue activa.” briefly. `--scene update` snapshots the prompt.
- **Tests** — 71 headless interaction/unit tests (update-only state machine, shell changes not masking, prompt accept/dismiss, Reiniciando frame, post-update notice timing/expiry, reduce motion and persistence isolation); the scripted scroll/navigation perf check reports `over budget 0`.

### Changed — information architecture v0.2 (scale-ready)

- **Inicio** rebuilt around discovery: 144 px compact hero carousel, bounded product grid visible on first paint, bounded business strip, "Ver todas / Ver todos" hand-offs to Explorar, "Vuelve a pedir" from real session orders, unified accent-insensitive search mode that lists matching products before businesses and never shows an empty business notice ahead of results.
- **Explorar** rebuilt as a browsing workspace: collapsible filter column (hierarchical categories by sector, searchable business selector with storefront link, price intervals, distance radius, favorites, 5-way sort), adaptive result grid, active-filter chips, and incremental "Cargar más" pagination.
- **Storefront**: dedicated business page with identity banner, real distance/prep/rating, in-store search, category chips, product grid and load-more; business cards on Inicio open it.
- **Global search**: command palette records recent searches (Cliente only), shows them on the empty deck, and offers a "Ver resultados en Explorar" hand-off; catalog index adds multi-token and NFD-tolerant accent folding.
- **Collapsible chat**: collapse button in the chat header, "Mostrar chat" capsule in the titlebar, focus hand-off both ways and automatic re-open on a new order.
- **Catalog index** (`src/index.rs`): OnceLock-backed categories, business/category product lists, ranked accent-folded search and cached zone distances used before rendering.
- **Scripts**: `scripts/perf-scroll.json` committed and documented.
- **Tests**: 62 headless interaction/unit tests (index unit tests included).

## [0.1.0] — 2026-12-21

First public desktop release of the LUMON neighborhood marketplace, built in
Rust with the Rune UI framework (no webview, no JavaScript).

### Added

- **Three separate profiles** — Cliente, Courier admin and Negocio, each with
  its own sidebar navigation, home landing and panel content. Profiles never
  mix; the bottom-left profile chip cycles them and resets per-role drafts.
- **Cliente home** — hero carousel with three real slides (featured product,
  top category, nearest business), primary/secondary CTA pair, search capsule
  with clear action, location pill, single-row category rail built from the
  catalog (zero-product categories hidden), horizontal business strip sorted by
  haversine distance from the selected zone, sortable product grid with
  favorites and quick-add, "Vistos recientemente" strip (session-local, max 8),
  and "Para ti" picks derived from favorites and orders with an honest catalog
  fallback.
- **Explorar** — full-page catalog browser with accent-insensitive search,
  single-row category and business rails, equal sort pills, honest
  "N de M productos" counts, active-filter chips and empty-state reset.
- **Product window** — photo pane, description, catalog option groups
  (required/optional, price deltas), quantity stepper, computed total,
  favorites, add-to-cart disabled until required options are chosen.
- **Checkout** — cart, pickup or express delivery on an OpenStreetMap frame of
  Limón (cropped raster matched to the pin projection), SINPE Móvil or cash
  payment (card visible and disabled as "Próximamente"), review, confirmation
  with a one-shot success ring.
- **Orders and tracking** — Pedidos panel with status stages, reorder and a
  tracking modal (timeline with pulsing active stage, summary, delivery,
  payment); confirmation exposes "Copiar número" (clipboard + toast) and the
  cart footer offers "Vaciar".
- **Temporary chat** — customer↔courier panel that opens automatically only
  while an order is active, with quick reply templates and no fake history.
- **Notifications** — titlebar bell with unread badge (capped "9+"), popover
  where each row marks itself read, closes and opens the related section;
  favorite saves push a notice.
- **Hero featured card** is interactive and runs the same action as the slide
  CTA; **Favoritos** exposes "Limpiar" (panel header) and "Explorar el
  catálogo" (empty state); **Ajustes** adds "Restablecer preferencias" and a
  conditional "Restablecer" theme control.
- **Onboarding** — first-run welcome overlay with live catalog counts, theme
  and appearance choices, reopenable from Ajustes or the command palette.
- **Command palette (Ctrl/Cmd K)** — folded accent-insensitive search with
  scoring, grouped results (Acciones, Categorías, Negocios, Productos),
  keyboard hints, carousel actions and reduced-motion toggle.
- **Ajustes** — compact two-column settings: Monochrome/Color theme with real
  token swatches, Sistema/Claro/Oscuro appearance, Sistema/Reducido motion
  override (`cx.reduced_motion`), profile switch, session clearing, shortcuts
  and data attribution.
- **Persistence** — theme, appearance, motion, zone, sort, selected business,
  favorites and onboarding state saved under the user config directory;
  preferences skipped during headless snapshot/script runs.
- **Rune-native motion** — SNAPPY interactive feedback, fast press curves,
  hero conic sheen (`LoopSpec::conic_angle` 12 s), onboarding band 14 s, map
  light sheen, skeleton shimmer, active-zone pulse, tracking-dot halo, and
  one-shot confirmation sequences; every loop holds a calm pose under Reduce
  Motion.
- **Catalog snapshot** — 68 products, 25 product categories, 6 businesses and
  real option groups with bundled WebP photos; OpenStreetMap attribution stays
  visible beside every map.

### Design and engineering

- Monochrome dark and monochrome white as primary themes; Color as an
  additional theme; tonal elevation with 1 px hairlines and zero drop shadows.
- 4 px spacing grid, documented type scale, documented component contracts in
  `DESIGN.md`; 31 design rules and roadmap in `ROADMAP.md`; effects research in
  `EFFECTS.md`; hot-swap architecture notes in `AGENT-DESKTOP.md`.
- 62 headless interaction tests covering navigation, profiles, catalog
  filters, product options, checkout flow, palette actions, notifications,
  tracking, onboarding, settings, persistence, recently viewed, favorites and
  modal dismissal.
- Frame budget verified with the scripted scroll run: `over budget 0 of 264`
  frames at 60 fps, p99 CPU under 8 ms in the optimized dev profile.

### Known limitations

- No backend connection: catalog comes from the bundled snapshot; cart,
  orders, chat, favorites and recently viewed are session-local.
- Card payment is intentionally disabled until a hosted provider is
  integrated.
- Single currency (CRC) and single city (Limón, Costa Rica).

[0.1.0]: https://github.com/otnel/lumon-desktop/releases/tag/v0.1.0
