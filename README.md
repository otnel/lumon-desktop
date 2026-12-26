# Lumon Desktop

Native **Rust** desktop app for LUMON — a neighborhood marketplace — built with
[Rune](https://github.com/anomalyco/rune), a GPU-rendered Rust UI framework with
no webview and no JavaScript runtime.

> **Source-available, not open-source.** Lumon Desktop is **source-available**
> software, not OSI-approved open source. The project's original source code and
> documentation are licensed under the MIT License in [`LICENSE`](LICENSE),
> subject to the additional usage restriction in [`NOTICE.md`](NOTICE.md) (which
> prohibits use by Anthropic and Claude). Together those two files define the
> terms for the project's materials. Third-party components remain under their
> own licenses; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

- **Repository:** `github.com/otnel/lumon-desktop`
- **Current version:** `0.2.0` (root `Cargo.toml`). No `v*` tag or GitHub
  Release has been published yet; see [`docs/RELEASING.md`](docs/RELEASING.md).
- **Supported platform:** Windows x64 (Windows 10/11, MSVC toolchain). Linux
  and macOS builds are not supported release targets.
- **Documentation index:** [`docs/README.md`](docs/README.md)

## Demo

https://github.com/user-attachments/assets/db6ce976-74db-44ad-a38f-89b44e2130c8

The clip shows the update prompt and the lens restart sequence that reveals the
interface after accepting a signed update.

## Documentation

| Document | What it covers |
|---|---|
| [`docs/README.md`](docs/README.md) | Documentation index, baseline, and privacy/security links. |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Components, trust boundaries, auth/Fleet flows, maps, updater, local files. |
| [`docs/BUILDING.md`](docs/BUILDING.md) | Windows prerequisites, builds, tests, snapshots, development overrides. |
| [`docs/SELF_HOSTING.md`](docs/SELF_HOSTING.md) | Fleet Node deployment, issuer/JWKS, Core boundaries, OpenTunnel/TLS, retention. |
| [`docs/RELEASING.md`](docs/RELEASING.md) | Version/tag rules, signing key, manifest build, release assets, rollback. |
| [`fleet/README.md`](fleet/README.md) | Fleet v1 HTTP/WebSocket wire contract, profile endpoints, configuration, CLI. |
| [`scripts/README.md`](scripts/README.md) | Perf script, catalog generation, and release manifest signing. |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Development setup, code rules, DCO, verification, pull request process. |
| [`ACKNOWLEDGEMENTS.md`](ACKNOWLEDGEMENTS.md) / [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) | Credits and binding third-party notices. |
| [`SECURITY.md`](SECURITY.md) | Private vulnerability reporting, supported versions, security boundaries. |
| [`PRIVACY.md`](PRIVACY.md) / [`TERMS.md`](TERMS.md) | Operator-neutral privacy notice and terms of use. |
| [`SUPPORT.md`](SUPPORT.md) / [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) | Support channels and conduct expectations. |
| [`ASSETS.md`](ASSETS.md) / [`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md) | Asset inventory, exclusions, provenance and trademark caveats. |
| [`AGENTS.md`](AGENTS.md) / [`DESIGN.md`](DESIGN.md) / [`CHANGELOG.md`](CHANGELOG.md) | Engineering rules, design contract, and notable changes. |

## Features

### Profiles

Three separate profiles — **Cliente**, **Negocio**, and **Courier admin** — each
with its own navigation, home, and content. Profile data never mixes.

- **Cliente:** Inicio, Explorar, Pedidos, Favoritos, Ajustes.
- **Negocio:** Panel, Pedidos, Productos, Promociones, Clientes, Horario,
  Ubicaciones, Equipo, Analíticas, Ajustes.
- **Courier admin:** Panel, Couriers, Entregas, Invitaciones, Incidentes,
  Reportes, Administración, Ajustes.

### Cliente marketplace

- **Inicio:** compact, bounded discovery home with a hero, global search and
  location pill, catalog-derived categories (only non-empty ones), "Para ti"
  picks derived from favorites and orders, "Vuelve a pedir", the session-local
  "Vistos recientemente" strip (max 8, hidden when empty), distance-sorted
  nearby businesses, a bounded product grid with sort, favorites, and
  quick-add, each section handing off to Explorar or a storefront.
- **Global search:** accent-folded scored ranking (`name` → name prefix → word
  prefix → contains → category → business → sector) backed by a shared catalog
  index, with session-local recent searches (max 6, deduplicated) and an
  explicit empty state.
- **Explorar:** collapsible filter column with hierarchical categories, a
  searchable business selector, price bands (`< ₡2.000`, `₡2.000–₡5.000`,
  `> ₡5.000`), distance bands (`≤ 1 km`, `≤ 3 km`), and sort options
  (Relevancia, Precio ↑, Precio ↓, Distancia, Calificación); removable
  active-filter chips, honest "N de M productos" counts, and incremental
  "Cargar más" pagination in steps of 24.
- **Storefronts:** dedicated business pages with banner, real metadata,
  storefront search, category chips, bounded product grid with load-more, and
  a back control restoring the previous view.
- **Product window:** bundled photo, description, real option groups
  (required/optional, multi-select caps, price deltas), quantity stepper,
  favorites, and add-to-cart.
- **Cart and checkout:** pickup or express delivery, review, confirmation, and
  order tracking. Local/offline checkout charges a flat **₡1.500** delivery
  fee (0 for pickup) and a fixed **₡150** LUMON platform service fee per order;
  the same breakdown (Subtotal, Envío, Servicio de plataforma, Total) appears
  in review, confirmation, and tracking. Signed-in Cliente checkout syncs the
  cart to the LUMON API, requests a server quote and payment methods, supports
  a SINPE receipt image picked from disk, and places the order server-side with
  an idempotent client request id; offline/local checkout keeps the on-device
  path. Payment is SINPE Móvil or cash; card is visible but disabled as
  "Próximamente".
- **Pedidos:** order cards with status timeline, reorder, copy order number,
  and a tracking modal (status timeline, item summary, delivery, payment).
- **Temporary customer↔courier chat:** opens only with an active order, offers
  quick-reply templates, and can collapse to hand the marketplace full width.
- **Notifications, onboarding, command palette, and toasts:** titlebar bell
  with unread count and read controls; first-run welcome overlay with theme and
  appearance choices (reopenable from Ajustes or the palette); `Ctrl/Cmd+K`
  command palette; non-blocking toasts.

### Negocio (merchant operations)

- Signed-in Negocio accounts create and own their business (name, category,
  address or lat/lng with Nominatim geocoding, and an interactive OpenStreetMap
  picker with pan, zoom, and click-to-place); cloud-backed businesses save the
  location through `business.update`.
- **Panel:** business identity, KPIs, catalog summary, and order queue preview.
- **Pedidos:** stage tabs and advance controls; cloud accounts load the real
  queue from `orders.queue`, while local orders advance on-device.
- **Productos:** cloud catalog from `products.list` and merchant categories
  from `products.merchantCategories`, or local catalog CRUD with
  SKU/stock/featured/availability; sold-out products are hidden from the
  public runtime catalog.
- **Promociones:** cloud promotions from `promotions.list` or local coupon CRUD.
- **Clientes:** customer summary plus cloud reviews from
  `reviews.listForBusiness`.
- **Horario:** weekly schedule from `business.settings` (`hours`) or local hours editor.
- **Ubicaciones:** business identity, address/map editing, and pause/resume.
- **Equipo:** cloud staff from `business.staff` or local team roles.
- **Analíticas:** real order totals, average ticket, top products, and local
  session detail; never sample data.
- Local businesses and available products are synced into the runtime catalog
  overlay, so Cliente can discover and buy them through Inicio, Explorar,
  storefronts, search, the product window, cart, and checkout.

### Courier admin and Fleet Node

Couriers join exclusively through the Fleet Node: an authenticated Lumon
mobile session redeems a one-time QR/code invite, and shifts, positions, and
metrics arrive through the node transport. There is no manual courier add and
no sample fleet in product builds.

- **Managed local Fleet Node (one click):** **Activar Fleet Node** in Panel or
  **Activar servicio** in Administración fetches LUMON Fleet issuer metadata
  (`GET /fleet/v1/issuer`), generates a local admin token, agency/node ids, a
  loopback port, and a SQLite path in the app config directory, registers the
  node with Core when a signed-in bearer is available, spawns the bundled
  `fleet-node` sidecar, waits for `/healthz`, saves `fleet-node.json`, and
  auto-starts it on later launches. Managed nodes default to **OpenTunnel**
  (`FLEET_TRANSPORT=opentunnel`, profile `default`, route `fleet`) with a
  stable tunnel identity under the app config directory; older direct configs
  migrate automatically. Developers may override with
  `LUMON_FLEET_NODE_URL` + `LUMON_FLEET_ADMIN_TOKEN` (developer/remote
  override only; tokens stay in memory).
- **Honest states:** without a node the console shows "Sin servicio" / "Solo
  datos locales" with no invented couriers, metrics, or positions.
- **Panel:** redesigned side-by-side live map and selected-courier detail,
  node-sourced KPI tiles (couriers, active shifts, live locations, open
  incidents), courier picker, and a rolling 10-minute GPS trail for the
  selected courier. GPS older than 120 s or from a disconnected courier is
  marked "Sin señal" with its timestamp; last-known positions are drawable only
  within the 10-minute window and stale positions never pull the map.
- **Couriers:** node roster with shared courier profile summaries, active
  shifts, latest position state, device sessions, and selection for the map.
  **Entregas:** express deliveries from the current session with tracking
  access and an honest empty state; no fabricated shift deliveries.
- **Invitaciones:** one-time 256-bit invite tokens with QR grid/join URL/code
  created on the node, an in-memory one-time token card, invite detail sheet,
  and revoke/delete confirmation flows. Invite tokens and QR data are never
  persisted or logged and are cleared on discard, sign-out, session clear, or
  when the invite is no longer active.
- **Incidentes:** node create and triage (open → acknowledged/in_progress →
  resolved/dismissed, reopen) with a read-only consult sheet, timeline,
  location attachment, and role-gated actions; local fallback stays honest
  when no node is configured.
- **Reportes:** CSV reports (fleet, incidents, audit) copied to the clipboard,
  never written to disk, with every cell quoted and formula-injection prefixes
  neutralized. LUMON order/delivery KPIs (30 days) are fetched from Core and
  attributed to active Fleet shift windows; if Core is unreachable they show as
  unavailable, never invented.
- **Administración:** simplified with disclosures for technical details,
  cleanup options, and role preview. Real node status
  (Disabled/Connecting/Online/Reconnecting/Error), connection checks, toggle-
  switched retention scopes for immediate scoped purge (Fleet Node
  `POST /fleet/v1/admin/retention/apply` with `scopes` or local policy), a session-only
  role preview with Rust `can(role, action)` guards (not multi-user auth),
  diagnostics, and a virtualized audit log (node or 256-event local store).
- **Profiles and identity sync:** the agency name/owner is published to the
  node's public fleet profile (`PUT /fleet/v1/admin/profile`, exposed through
  `GET /fleet/v1/capabilities`), and couriers can share or withdraw their
  contact, vehicle, service area, and metrics via `PUT /fleet/v1/me/profile`.
- **Core reporting:** when registered/configured, the node replicates
  structured reports and aggregated metrics from a durable SQLite outbox to
  `POST /fleet/v1/ingest`, publishes its public origin to
  `POST /fleet/v1/nodes/origin`, and never sends raw GPS or the 10-minute trail.
  See [`fleet/README.md`](fleet/README.md) and
  [`docs/SELF_HOSTING.md`](docs/SELF_HOSTING.md).

### Maps and location

- **User-entered location:** no hardcoded zone presets. The location modal
  accepts a place/address label plus lat/lng, "Buscar dirección" geocodes via
  Nominatim (country code CR), and "Usar mi ubicación" uses the Windows OS
  Geolocator permission flow (denied/unavailable states shown inline).
  Distances use haversine from the chosen point; when unset the UI reads
  "Sin ubicación" / "Elegir ubicación". Courier admin can also change the
  agency location.
- **Tile-backed maps:** four raster layers — Esri **Mínimo** (default), Esri
  **Oscuro**, Esri **Calles**, and OpenStreetMap **Standard** — with per-layer
  attribution always visible. The view fetches tiles one zoom level higher for
  2× density, loads center-out in parallel, paints cached parent/child tiles
  while exact tiles arrive, and falls back to the bundled Limón raster only in
  offline/headless builds.
- **Map settings:** persisted layer, auto-fit detail (Amplia / Barrio /
  Cercana), courier follow mode (Seguir a los couriers / Mover libremente), and
  trail refresh interval (5 s / 8 s / 20 s / Solo con Actualizar; default 8 s).
- **Disk tile cache:** public tiles are cached under
  `%APPDATA%\lumon-desktop\map-cache\<layer>\<z>\<x>_<y>.tile` with a 2 MiB
  per-tile cap and atomic temp-file rename; paths use only layer keys and
  numeric coordinates, so user input never reaches the filesystem.

### Accounts, settings, and local data

- **Online accounts:** interactive launches use the configurable LUMON API
  (default `https://api.pymeshub.lat`, override `LUMON_API_URL`) for
  email/password sign-in, registration with a four-part legal name (first
  name, optional middle name, first and second last names), email, password +
  confirmation (minimum 12 characters, reveal toggle), Costa Rican cédula
  validation, role, age, terms and privacy consent, 6-digit
  email verification/resend, session bearer storage, sign-out, and role
  resolution via `users.me`.
- **Social and passkey handoffs:** Google (`pymeshub://auth/google`), Apple
  (public-site `/auth/desktop/start`), and Passkey browser sign-in return
  through `pymeshub://auth/desktop` and exchange a short-lived, attempt-bound
  ticket at `/auth/desktop/exchange`. The `pymeshub` URL scheme is registered
  per user at launch. **Ajustes → Seguridad → Passkeys y seguridad** opens the
  public web origin's security page (sign-in required; `LUMON_WEB_URL`
  overrides `https://lumon.sh`).
- **Local/headless auth fallback:** `--snap`, `--script`, and unit tests use a
  deterministic local account store under the config dir (`accounts.txt`,
  `session.txt`, `email-outbox.txt`) with salted PBKDF2-HMAC-SHA-256 password
  digests and a local verification-code preview. It is not the interactive
  production auth path.
- **Ajustes:** theme style, appearance, motion (Sistema/Reducido), map card
  (layer, follow mode, initial detail, refresh interval, user location),
  Updates card (current version, check, progress, auto-update toggle),
  Security card, profile/sign-out, session actions (reset filters, clear cart,
  and explicit confirmation dialogs for resetting preferences and clearing
  session data), shortcuts, and data attribution/credits.
- **Persistence:** theme, appearance, motion, user location, map
  layer/detail/auto-fit/refresh, sort, favorites, onboarding, auto-update,
  local merchant records, and local Fleet console records persist in
  `%APPDATA%\lumon-desktop\prefs.txt` (sanitized and capped). Cart, checkout
  drafts, orders, chat messages, notifications, progress, and downloaded paths
  are session-local. Legacy manual courier/sample keys are ignored on load.

### Signed updates (Windows x64)

- Background checks fetch the GitHub Releases `manifest.json` and
  `manifest.sig` (default
  `https://github.com/otnel/lumon-desktop/releases/latest/download/manifest.json`),
  verify an embedded Ed25519 public key in `src/updater/verify.rs`, validate
  schema/channel/semver/HTTPS URLs/SHA-256/size, and only offer a strictly
  newer version.
- Both `lumon-desktop.exe` and `fleet-node.exe` are streamed with size caps,
  checked for exact size and SHA-256 while downloading and again before
  activation, staged under `%LOCALAPPDATA%\Lumon\staging`, and installed under
  `versions/<version>/`.
- The root `lumon-desktop.exe` launcher reads `update-state.json`; accepting an
  update commits the version, plays the one-shot lens transition, and spawns a
  detached `--update-helper` to relaunch after the old process exits. A new
  version confirms setup after startup; a crash before confirmation rolls back
  to the previous version on the next launch. Config, SQLite databases, and
  sessions live outside the versioned install root and stay untouched.
- **Ajustes → Actualizaciones** shows the current version, status/error,
  download progress, **Buscar**, **Reiniciar** when ready, and the persisted
  **Actualizaciones automáticas** toggle (launch + every 6 hours). The update
  prompt appears bottom-left; navigation, theme, profile, and storefront
  changes never mask the UI. The updater is Windows-only.
- Development overrides: `LUMON_UPDATE_MANIFEST_URL`,
  `LUMON_UPDATE_SIGNATURE_URL`, `LUMON_UPDATE_INSTALL_ROOT`, and
  `LUMON_UPDATE_AVAILABLE`. Private keys, signatures, and secrets are never
  committed; the signing key exists only as the GitHub Actions secret
  `UPDATE_SIGNING_KEY`.

### Themes and Quiet Interface

- **Five themes:** **Monocromo** (default; monochrome dark and white),
  **Ultramar** (`Color`, Electric Ultramarine), **Esmeralda**, **Atardecer**,
  and **Violeta**, each with dark and light appearance; **Apariencia**
  (Sistema / Claro / Oscuro) is a separate axis.
- **Quiet Interface:** one page title, one section title, hierarchy from size
  and weight, one accent action per region, selected controls using
  `accent_soft` + `accent_text` + hairline, tonal depth with 1 px hairlines
  and zero drop shadows, shared primitives in `src/ui.rs`,
  `src/marketplace_ui.rs`, and `src/merchant_ui.rs`, and 60 Hz SNAPPY
  micro-interactions that respect Reduce Motion. See [`DESIGN.md`](DESIGN.md).

## Requirements

The supported build and release path is **Windows x64**.

1. **Rust `1.99.1`** via `rustup`. `rust-toolchain.toml` pins the channel and
   components (`clippy`, `rustfmt`).
2. **Visual Studio C++ build tools** with the MSVC linker and a Windows 10/11
   SDK, including `rc.exe` for the embedded application icon
   (`resources/windows/lumon.rc`).
3. **Git**, to fetch the pinned Rune git dependency.
4. **Node.js 24** only for building/signing release manifests with
   `scripts/release_manifest.mjs` (not needed to run the app).
5. **Optional Rune CLI**, pinned to the same revision:

   ```powershell
   cargo install --git https://github.com/anomalyco/rune --rev 705c95710c6ed650dcb5888081542f3efbd27a1e rune-cli
   ```

Rune is pinned to `705c95710c6ed650dcb5888081542f3efbd27a1e` in `Cargo.toml`.
The desktop crate uses Rust edition 2024; the `fleet/` workspace uses edition
2021 and has its own `Cargo.lock`. The desktop depends on
`fleet/crates/fleet-protocol` by path and both workspaces share that protocol
crate.

## Build, run, and test

From the repository root:

```powershell
# Smooth production build (recommended for real use)
cargo run --release

# Optimized dev profile (crate opt-level 1, dependencies opt-level 2)
cargo run
```

For the Courier admin Fleet console, build the sidecar so it sits next to the
desktop binary (or in `fleet\target\release` for development):

```powershell
cargo build --release --manifest-path fleet\Cargo.toml -p fleet-node
cargo build --release --manifest-path fleet\Cargo.toml -p fleet-cli   # optional operator CLI
```

Packaged builds place `fleet-node.exe` beside `lumon-desktop.exe`. The
managed node also honors `LUMON_FLEET_NODE_BIN` and searches
`fleet\target\{release,debug}` in the executable's ancestors during
development. See [`docs/BUILDING.md`](docs/BUILDING.md).

Tests and checks:

```powershell
cargo test
cargo test --manifest-path fleet\Cargo.toml
cargo clippy --all-targets
cargo clippy --manifest-path fleet\Cargo.toml --all-targets
cargo fmt --all -- --check
```

Headless snapshots and frame-budget script (dev profile only; the release
profile does not expose these flags):

```powershell
cargo run -- --snap target/home.png --theme dark
cargo run -- --snap target/home-light.png --theme light
cargo run -- --snap target/color-dark.png --theme dark --scene color-dark
cargo run -- --snap target/product.png --scene product
cargo run -- --script scripts/perf-scroll.json   # must report "over budget 0"
```

`--snap <png>` renders a frame; `--theme dark|light`, `--scene <name>`,
`--size WxH`, and `--tree` are available in dev builds. Headless runs start
from a clean deterministic state and do not read or write preferences or
accounts. The perf script passes only when it reports `over budget 0`; see
[`scripts/README.md`](scripts/README.md).

### Scenes

Current headless scenes (`--scene`):

`chat`, `courier`, `courier-admin`, `courier-invitations`,
`courier-incidents`, `courier-reports`, `courier-administration`, `merchant`,
`merchant-setup`, `merchant-catalog`, `merchant-promos`, `merchant-hours`,
`merchant-locations`, `merchant-team`, `merchant-analytics`, `location`,
`product`, `cart`, `payment`, `palette`, `onboarding`, `explore`,
`notifications`, `tracking`, `color-dark`, `color-light`, `emerald-dark`,
`emerald-light`, `sunset-dark`, `sunset-light`, `violet-dark`, `violet-light`,
`mono-dark`, `mono-light`, `done`, `recent`, `storefront`, `search`,
`explore-filters`, `chat-collapsed`, `settings`, `hero-1`, `hero-2`, `update`,
`signin`, `signin-cloud`, `signup`, `verify`, `favorites`.

### Packaging

```powershell
rune bundle
```

Bundle metadata lives in `rune.toml` (`[bundle]`, app id `com.lumon.desktop`,
icon under `assets/icons/`). The optional Rune CLI is required for
`rune dev` / `rune bundle`.

## Configuration and external endpoints

All overrides are process environment variables honored **only in debug builds**
(`cargo run`, tests); release builds ignore them and use the production
defaults below. None are required for a local/offline run. Never commit tokens,
signing keys, or account data.

| Variable | Default / effect |
|---|---|
| `LUMON_API_URL` | LUMON API base URL. Default `https://api.pymeshub.lat`. Used for auth, registration, user roles, merchant data, catalog warmup, Fleet issuer/registration, and order KPIs. |
| `LUMON_WEB_URL` | Public web origin for Apple/passkey handoffs and the passkey security link. Default `https://lumon.sh`. |
| `LUMON_FLEET_NODE_URL` | Developer/remote Fleet Node base URL (or full `/fleet/v1/admin/live` WebSocket URL). Must be paired with `LUMON_FLEET_ADMIN_TOKEN`; a partial pair is ignored. Takes precedence over a managed local node. |
| `LUMON_FLEET_ADMIN_TOKEN` | Fleet admin bearer token for the env override. Sent only in the `Authorization` header; memory-only, never persisted or logged. |
| `LUMON_FLEET_NODE_BIN` | Explicit path to `fleet-node.exe` for managed local activation. |
| `LUMON_UPDATE_MANIFEST_URL` | Updater manifest URL override (default GitHub Releases `.../releases/latest/download/manifest.json`). |
| `LUMON_UPDATE_SIGNATURE_URL` | Updater signature URL override (default `manifest.sig` next to the manifest). |
| `LUMON_UPDATE_INSTALL_ROOT` | Overrides `%LOCALAPPDATA%\Lumon` for updater tests/development. |
| `LUMON_UPDATE_AVAILABLE` | Development prompt flag for the update UI; not a substitute for a verified update. |
| `LUMON_EXPORT_DIR` | Input directory for `scripts/gen_catalog.py`; not needed at runtime. |

Other network peers used at runtime:

- **GitHub Releases** — signed update manifest, signature, and Windows
  artifacts.
- **Esri ArcGIS Online** (`server.arcgisonline.com`, keyless raster tiles) for
  Mínimo/Oscuro/Calles layers, and **OpenStreetMap**
  (`tile.openstreetmap.org`) for the Standard layer.
- **Nominatim** (`nominatim.openstreetmap.org`, country code CR) for address
  and place geocoding.
- **LUMON Core / API boundary** — external issuer metadata, node registration,
  origin publication (`POST /fleet/v1/nodes/origin`), report ingestion
  (`POST /fleet/v1/ingest`), and order KPIs
  (`GET /fleet/v1/nodes/{nodeId}/order-metrics`). Core is not part of this
  repository.

### Local and offline mode

- In interactive sessions, LUMON Desktop fetches the live LUMON catalog from the
  API (`businesses.list` and `products.byId` with their option groups and
  images) and uses it as the marketplace base, remapping favorites, cart lines,
  orders, and merchant drafts when it replaces the fallback. The bundled
  snapshot (`src/catalog.rs`: 68 products across 25 product categories, 6
  businesses, 18 root sectors with 10 category covers, option groups,
  descriptions) remains the offline/headless fallback when the API is
  unreachable or headless tooling runs. Local merchant businesses and products
  are appended through the same runtime catalog overlay with dynamic index
  rebuilds.
- If the API is unreachable at launch, the stored session is kept with the last
  local profile and retried later; the bundled catalog remains available as a
  fallback, and sign-in, registration, catalog loading, checkout, and cloud
  merchant reads surface explicit connection errors rather than fake data.
- Headless runs and tests use the local account fallback, bundled catalog, and
  bundled Limón map raster. Interactive maps use network tiles with a
  persistent disk cache, so recent areas can render offline.
- Fleet works only with a configured node: managed local sidecar or env
  override. Without one, Courier admin shows honest "Sin servicio" / "Solo
  datos locales" states and makes no Fleet network call.
- Local checkout, cart, orders, favorites, chat, and preferences work locally;
  preferences and local merchant/Fleet console records persist in `prefs.txt`.

### Local files (Windows)

| Path | Contents |
|---|---|
| `%APPDATA%\lumon-desktop\prefs.txt` | Local prefs and local merchant/legacy Fleet console records (not encrypted). |
| Windows Credential Manager (`lat.pymeshub.desktop` / `api-bearer`) | API bearer token for the signed-in account, encrypted by Windows. Legacy `cloud-token.txt` is migrated once and deleted. |
| `%APPDATA%\lumon-desktop\fleet-node.json` | Managed local node config: admin token, ids, port, DB path, OpenTunnel settings, optional Core ingest token. Protect this file. |
| `%APPDATA%\lumon-desktop\fleet-node.sqlite3` (+ WAL/SHM) | Managed node SQLite database; no GPS history older than 10 minutes. |
| `%APPDATA%\lumon-desktop\fleet-node.log` | Managed node process output. |
| `%APPDATA%\lumon-desktop\opentunnel-data\` | Stable managed OpenTunnel identity/config/state. |
| `%APPDATA%\lumon-desktop\map-cache\` | Persisted public raster tiles. |
| `%APPDATA%\lumon-desktop\accounts.txt`, `session.txt`, `email-outbox.txt` | Local fallback auth store (headless/tests/local fallback). |
| `%LOCALAPPDATA%\Lumon\` | Versioned updater install root: root launcher, `update-state.json`, `versions\<version>\`, `staging\`, `update.log`. |

## Fleet Node (one click)

Non-technical Courier admins do not configure environment variables. In
**Administración** (or the Panel no-service state) press **Activar Fleet
Node** / **Activar servicio**:

1. The desktop fetches Fleet issuer metadata/JWKS from the configured LUMON
   API (`GET /fleet/v1/issuer`) and validates the returned URLs.
2. It generates a local admin token, agency/node ids, a free loopback port,
   and a SQLite path under the app config directory.
3. When a signed-in bearer is available, it registers the node
   (`POST /fleet/v1/nodes/register`) and stores the returned per-node ingest
   token for optional Core reporting. Registration failure does not prevent
   the node from starting.
4. It starts the bundled `fleet-node` sidecar with OpenTunnel as the managed
   default transport, waits up to 30 seconds for `/healthz`, persists
   `fleet-node.json`, connects the REST/WebSocket bridge, and auto-starts the
   node on later launches. Existing direct-mode managed configs migrate to a
   fresh loopback port + OpenTunnel.
5. LUMON Core owns the signing identity; the desktop never generates an issuer
   or invents a fake identity/metrics.

Developers can override with `LUMON_FLEET_NODE_URL` +
`LUMON_FLEET_ADMIN_TOKEN`. Without a node the console keeps honest "Sin
servicio" / "Solo datos locales" states. Packaging must place `fleet-node.exe`
beside `lumon-desktop.exe`; see [`fleet/README.md`](fleet/README.md) and
[`docs/SELF_HOSTING.md`](docs/SELF_HOSTING.md).

## Release and updates

`Cargo.toml` is the version source. Current state: `0.2.0`; no `v*` release
tag or GitHub Release has been published yet (one older non-release tag exists
in origin). Publishing a release:

1. Bump `version` in `Cargo.toml` (and `Cargo.lock` if needed) and commit.
2. One-time maintainer setup: generate an Ed25519 key with
   `node scripts/release_manifest.mjs keygen`; embed `UPDATE_PUBLIC_KEY_HEX` in
   `src/updater/verify.rs` (rotate only together with a new app release) and
   store `PRIVATE_KEY_BASE64` as the GitHub Actions secret
   `UPDATE_SIGNING_KEY`.
3. Push a tag matching the crate version, e.g.
   `git tag v0.2.0 && git push origin v0.2.0`.

`.github/workflows/release.yml` verifies the tag matches `Cargo.toml`, runs
both test suites, checks legal/asset release gates, builds
the desktop app and `fleet-node.exe`, computes SHA-256 and sizes, writes
`manifest.json`, signs it into `manifest.sig` with the secret, stages the
required legal notices, and publishes immutable assets to the GitHub Release.
The workflow fails closed when the signing secret is missing. The app
downloads from `releases/latest/download/manifest.json`, so no GitHub API
token or rate-limited API call is needed. Full details and the pre-tag
checklist are in [`docs/RELEASING.md`](docs/RELEASING.md).

## Catalog, maps, and assets

- `src/catalog.rs` holds the generated offline/headless fallback snapshot (68 products,
  25 product categories, 6 businesses, 18 root sectors, option groups,
  descriptions). Regenerate it from JSON exports with `scripts/gen_catalog.py`;
  do not hand-edit it. The export inputs are not shipped in this repository;
  see [`scripts/README.md`](scripts/README.md).
- Map surfaces use live Esri/OpenStreetMap raster tiles with a disk cache and a
  bundled `assets/photos/map-limon.webp` offline/headless fallback. Required
  attribution is shown for the active layer. `assets/photos/map-limon.webp` is
  OpenStreetMap-derived and remains subject to OpenStreetMap attribution and
  ODbL terms.

### Asset exclusion and provenance

The following project assets have **not** had provenance, ownership, releases,
or trademark status verified, and are **excluded from public credits and
acknowledgements** (including `ACKNOWLEDGEMENTS.md` and
`THIRD_PARTY_NOTICES.md`):

- catalog photos: `assets/photos/products/*`, `assets/photos/businesses/*`,
  `assets/photos/categories/*`
- `assets/photos/landing-hero.webp`
- `assets/media/*` (`lumon-desktop.png`, `lumon-update-wave.mp4`)
- the B3 Beacon mark, the `BEACON` constant in `src/icons.rs`, and every app
  icon/favicon/platform icon under `assets/icons/*`
- the generated catalog snapshot `src/catalog.rs` that embeds those photos and
  real marketplace data

These files currently remain in the repository and are embedded in local
builds (catalog photos in `src/catalog.rs`, icons via the Windows resource);
they are **not** cleared for public redistribution and are excluded from public
credits. Do not reuse, reproduce, republish, sublicense, or redistribute them
until provenance and trademark status are confirmed. A public release is
blocked until each is replaced, cleared, or removed; the release workflow
checks `ASSETS.md`. No rights or credits are invented for them. See
[`ASSETS.md`](ASSETS.md), [`assets/README.md`](assets/README.md), and
[`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).

## Layout

```
src/main.rs          Role, State, scenes, app icon, startup, poll
src/view.rs          Borderless titlebar, sidebar, floating panels, modals, toasts
src/home.rs          Cliente home, categories, products, businesses, favoritos
src/explore.rs       Explorar: filter column, active chips, incremental load-more
src/index.rs         Shared catalog indexes, accent-folded search, geo distances
src/storefront.rs    Business storefronts (banner, search, categories, products)
src/deals.rs         "Para ti" picks, "Vistos recientemente", "Vuelve a pedir"
src/shop.rs          Product window, cart, checkout, fees, orders, confirmation
src/location.rs      User location modal, OSM map panel, distances, geocoding hooks
src/map_tiles.rs     Four basemap layers, attributions, tile projection, fallback
src/map_cache.rs     Persistent on-disk map tile cache
src/roles.rs         Negocio (Panel/Pedidos/Productos/Clientes) + Courier deliveries
src/merchant.rs      Owned business setup, local catalog CRUD, runtime catalog sync
src/merchant_ui.rs   Shared operations primitives (Negocio + Fleet console)
src/ui.rs            Quiet UI primitives, disclosures, focus helpers
src/marketplace_ui.rs Shared product/business cards
src/agency.rs        Owner-scoped Fleet dashboard: side-by-side map/detail, roster
src/agency_ops.rs    Fleet console: invites/QR/detail, incidents/consult, reports,
                     admin disclosures, retention toggles, diagnostics, virtual audit
src/fleet_node/      Fleet Node bridge: config, model, REST/WS client, actions, managed
src/updater/         Signed GitHub Releases updater: manifest, verify, install, worker
src/auth.rs          Auth overlay, local fallback accounts, session apply/sign-out
src/auth_validate.rs Registration validation (cédula, email, password rules)
src/cloud.rs         LUMON API client, auth, OAuth/passkey handoffs, merchant
                     reads, geocoding, tile fetch, device location
src/settings.rs      Ajustes: theme, appearance, map, updates, security, session
src/onboarding.rs    First-run welcome overlay
src/notifications.rs Titlebar bell + notices panel
src/chat.rs          Temporary customer↔courier chat panel
src/tracking.rs      Order tracking modal
src/persistence.rs   Local preferences encode/load/autosave
src/transition.rs    Update-only lens transition + update prompt/notice
src/toasts.rs        Toast queue and view
src/catalog.rs       Generated catalog snapshot (do not hand-edit)
src/photos.rs        ImageCache loading, tiles, settle_ready
src/theme.rs         Five theme styles, appearance, tokens, type scale
src/icons.rs         Lucide-geometry stroke icons + B3 Beacon mark
fleet/               Fleet workspace: fleet-protocol, fleet-node, fleet-transport,
                     fleet-cli (shared fleet-protocol imported by the desktop)
docs/                Public technical documentation
assets/              Icons, photos, media (see ASSETS.md for exclusions)
scripts/             Catalog generator, perf script, release manifest signer
DESIGN.md            Canonical design direction
```

## Privacy, security, and contributing

- Report vulnerabilities privately per [`SECURITY.md`](SECURITY.md); do not
  open public issues with exploit details.
- The operator-neutral privacy notice is [`PRIVACY.md`](PRIVACY.md); terms are
  in [`TERMS.md`](TERMS.md). A distributor or Backend/Fleet operator is
  responsible for its deployment's data and support.
- Contributions are welcome under the project's source-available terms; read
  [`CONTRIBUTING.md`](CONTRIBUTING.md), [`AGENTS.md`](AGENTS.md), and
  [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md). Commits require a DCO sign-off.
- No secrets, tokens, personal data, internal hostnames, or production
  credentials may be committed. Fleet and auth tests generate ephemeral keys
  at runtime.

## License

Lumon Desktop is **source-available**, not open-source software. The project's
original source code and documentation are governed by:

1. [`LICENSE`](LICENSE) — the MIT License (Copyright © 2026 Otnel); and
2. [`NOTICE.md`](NOTICE.md) — an additional usage restriction that prohibits
   access or use by Anthropic PBC, Claude, and related products/agents.

All other use is governed by the MIT License together with `NOTICE.md`.
Third-party components remain under their own licenses, summarized in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) with human-readable thanks in
[`ACKNOWLEDGEMENTS.md`](ACKNOWLEDGEMENTS.md). The unverified assets listed
above are excluded from public credits and are not licensed or redistributed
until cleared; see [`ASSETS.md`](ASSETS.md) and
[`docs/LICENSING.md`](docs/LICENSING.md).
