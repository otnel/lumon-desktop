# Architecture

This document describes the current LUMON Desktop system: what runs on the
user's Windows machine, what talks to LUMON's external services, and where the
security and data boundaries are. It reflects the code in this repository, not
a future roadmap.

## System at a glance

LUMON Desktop is one native Rune binary plus a bundled `fleet-node.exe`
sidecar for the Courier admin Fleet console. The desktop crate contains no
server code; the self-hosted Fleet crates live under `fleet/crates/` in the
same root Cargo workspace.

```text
                         Windows workstation
 ┌──────────────────────────────────────────────────────────────────┐
 │  lumon-desktop.exe  (Rune UI; Cliente / Negocio / Courier admin) │
 │                                                                  │
 │  auth + cloud bridge ────────┐        ┌── Fleet admin bridge ──┐ │
 │  marketplace UI              │        │  REST + WebSocket      │ │
 │  signed updater              │        │  (Bearer in header)    │ │
 │  map tiles + disk cache      │        └───────────┬────────────┘ │
 └──────────────┬───────────────┘                    │              │
                │ HTTPS                              │ loopback or  │
                ▼                                    ▼ remote origin
 ┌──────────────────────────────┐       ┌───────────────────────────┐
 │ LUMON API / Core boundary    │       │ fleet-node.exe (sidecar)  │
 │  (LUMON API)                 │◄──────│  Fleet v1 HTTP + WS       │
 │  default api.pymeshub.lat    │ ingest│  SQLite; 10-min GPS trail │
 │  auth, roles, catalog,       │ origin│  optional Core reporting  │
 │  merchant data, Fleet issuer │       │  managed: OpenTunnel by   │
 │  + node registration/KPIs    │       │  default; env overrides   │
 └──────────────────────────────┘       └───────────┬───────────────┘
                ▲                                    │
                │ OAuth / passkey browser handoff    │ HTTPS via
                │                                    │ OpenTunnel or
        public web origin (lumon.sh)                 │ reverse proxy
                                                     ▼
                                            mobile courier clients

 Other desktop network peers:
   GitHub Releases (signed manifest + binaries)
   Map tile providers: Esri and OpenStreetMap
   Nominatim geocoding (country code CR)
```

The LUMON API is external to this repository and defaults to
`https://api.pymeshub.lat`; `LUMON_API_URL` overrides it in debug builds only.
The public web origin defaults to `https://lumon.sh`; `LUMON_WEB_URL` overrides
it in debug builds only. **LUMON Core**
is the backend boundary behind or alongside the API that owns identity and
verification, issues Fleet courier credentials, provides issuer/JWKS metadata,
registers nodes, ingests structured reports, and computes order/delivery KPIs.
Core is not part of this repository; see [Self-hosting](SELF_HOSTING.md).

## Desktop application

- **UI runtime:** Rune, pinned in `Cargo.toml` to
  `705c95710c6ed650dcb5888081542f3efbd27a1e`. Rune renders the shell and
  screens directly on the GPU; there is no webview and no JavaScript runtime.
  The app is `#![forbid(unsafe_code)]`.
- **Profiles:** `Cliente`, `CourierAdmin`, and `Negocio` have separate
  navigation and content and are never mixed. `Role` and the central `State`
  live in `src/main.rs`.
- **Shell:** `src/view.rs` renders the borderless titlebar, collapsible
  sidebar, floating panels, modal mounting, and toasts. `src/theme.rs` owns
  theme styles (`Mono`, `Color`, `Emerald`, `Sunset`, `Violet`) and appearance
  (`Sistema`, `Claro`, `Oscuro`).
- **Marketplace:** `src/home.rs`, `src/explore.rs`, `src/storefront.rs`,
  `src/deals.rs`, `src/shop.rs`, `src/index.rs`, and `src/catalog.rs` cover
  discovery, the shared catalog index, product windows, cart/checkout, and
  orders. Production builds ship no bundled catalog: interactive sessions fetch
  the live LUMON API catalog, reuse a 12-hour disk cache (catalog JSON + remote
  media), and merge local merchant products into the runtime catalog overlay,
  remapping indices on rebuild. Signed-in checkout syncs the cart, reads server
  quotes/payment methods, uploads SINPE proof, and places orders with
  `orders.place`; offline/local checkout stays on-device.
- **Operations:** `src/roles.rs`, `src/merchant.rs`, `src/merchant_ui.rs`,
  `src/agency.rs`, `src/agency_ops.rs`, `src/marketplace_ui.rs`, and
  `src/ui.rs` provide the Negocio console and Courier admin Fleet console,
  using shared tonal primitives and stable element keys.
- **Network workers:** `src/cloud.rs` owns the API/auth/merchant requests,
  geocoding, device-location permission events, map tile fetches, and remote
  images. `src/fleet_node/` owns the Fleet Node admin REST/WebSocket client
  and managed local node lifecycle. Work runs on worker threads; `State` is
  updated on the UI thread when the poll hook drains events.
- **Persistence:** `src/persistence.rs` reads/writes a small `key=value` prefs
  file; `src/auth.rs` owns the local fallback account store used by headless
  snapshots and tests.
- **Presentation layers:** `src/photos.rs` caches decoded images; `src/ui.rs`
  and `src/marketplace_ui.rs` hold shared controls/cards. `src/transition.rs`
  runs the update-only 1.7 s Rune compositor lens sequence; normal navigation
  and theme changes never mask the UI.

### Native hot-swap shell/runtime (personal installs)

A separate native-Rust path for updating without closing the window lives in
three workspace crates. Since 0.3.2 the personal installer ships
`lumon-shell.exe` and the initial `lumon-runtime.exe` as the default runtime;
the 0.3.2 bridge migrates older `versions/` installations once while managed
MSI installs keep the desktop executable:

- `crates/lumon-protocol` — versioned IPC messages (pointer, wheel, keyboard
  input, updater status, window actions, deep links), snapshot envelope and
  framed RGBA8 frames.
- `crates/lumon-shell` — persistent native shell: owns the top-level window
  and custom chrome, attaches Rune through `embed::LayerHost`, receives runtime
  frames, renders them in its compositor, forwards input, runs the update lens
  with the verbatim `src/transition.rs` shader, owns single-instance/deep-link
  forwarding, signed manifest-v2 runtime + Fleet Node updates, old-runtime
  cleanup and crash recovery.
- `crates/lumon-runtime` — versioned windowless Rune process rendered through
  `rune::tooling::HeadlessStepper`. It compiles the real application modules
  from `src/` via path includes (shared with the standalone binary), loads the
  signed-in session, restores a versioned app snapshot, emits `ready` once
  content is presentable and answers snapshot/drain/quit.

The validated flow swaps real-app generations v1 → v2 in the same shell
process/window while keeping the active Explorar search and signed-in session.
The legacy update popup/updater is disabled inside shell-hosted runtimes and
update acceptance is routed to the shell, which verifies signed manifest v2
updates, stages versioned runtimes and Fleet Node, prunes older runtimes after
commit and keeps the active runtime if a swap fails; F5 remains available as a
local development hot-swap trigger. Design rationale is in
[`adr/0001-native-hot-swap-spike.md`](adr/0001-native-hot-swap-spike.md) and
the wire/lifecycle contract in
[`HANDOFF_PROTOCOL.md`](HANDOFF_PROTOCOL.md). Further hardening can still move
session storage into a shell-owned vault, expand IME/accessibility coverage and
replace the RGBA8 pipe transport with shared memory/GPU frames if profiling
requires it.

### Module map (high level)

| Area | Main files |
|---|---|
| Entry, state, scenes, poll | `src/main.rs`, `src/view.rs`, `src/toasts.rs` |
| Marketplace and catalog | `src/home.rs`, `src/explore.rs`, `src/index.rs`, `src/storefront.rs`, `src/deals.rs`, `src/shop.rs`, `src/catalog.rs` |
| Location, maps, images | `src/location.rs`, `src/map_tiles.rs`, `src/map_cache.rs`, `src/photos.rs` |
| Auth and API | `src/auth.rs`, `src/auth_validate.rs`, `src/cloud.rs` |
| Negocio and shared operations UI | `src/roles.rs`, `src/merchant.rs`, `src/merchant_ui.rs`, `src/marketplace_ui.rs`, `src/ui.rs` |
| Courier admin and Fleet bridge | `src/agency.rs`, `src/agency_ops.rs`, `src/fleet_node/` |
| Updates and transition | `src/updater/`, `src/transition.rs` |
| Preferences and support | `src/persistence.rs`, `src/settings.rs`, `src/onboarding.rs`, `src/notifications.rs`, `src/chat.rs`, `src/tracking.rs`, `src/palette.rs`, `src/theme.rs`, `src/icons.rs` |
| Fleet crates | `fleet/crates/fleet-protocol`, `fleet-node`, `fleet-transport`, `fleet-cli` (root workspace members) |

## Trust boundaries and flows

### 1. Desktop ↔ LUMON API / Core

- Interactive launches use the configurable LUMON API for email/password
  sign-in, registration, 6-digit email verification, session validation,
  `users.me` role resolution, catalog/merchant data, and Fleet order metrics.
- The API client uses blocking `reqwest` + `rustls` on worker threads. The
  bearer token is stored in **Windows Credential Manager** (generic credential
  service `lat.pymeshub.desktop`, account `api-bearer`) and is sent in request
  headers. A legacy `cloud-token.txt` is read once for migration and deleted.
  The token is not committed to the repository.
- Auth methods exposed by the desktop:
  - **Email/password:** API sign-in and registration with terms, age, and
    privacy consent; verification code entry/resend.
  - **Google:** browser OAuth; the return deep link is
    `pymeshub://auth/google`.
  - **Apple:** browser handoff through the public web origin's
    `/auth/desktop/start` flow; the browser returns through the registered
    `pymeshub://auth/desktop` deep link.
  - **Passkey:** browser sign-in / WebAuthn handoff on the public site,
    returning through the same `pymeshub://auth/desktop` ticket exchange at
    `/auth/desktop/exchange`. The account menu's **Passkeys y seguridad**
    action opens the web security settings.
  - Capability discovery uses the API's auth provider/passkey capability
    responses; unavailable methods stay disabled or explain the missing
    server support.
- Headless snapshots, scripts, and tests keep the deterministic local account
  fallback (`accounts.txt`, salted PBKDF2-HMAC-SHA-256, `session.txt`, and a
  local `email-outbox.txt` preview); it is not the interactive production auth
  path.

### 2. Desktop ↔ Fleet Node

The Courier admin profile has two ways to obtain a Fleet Node connection:

1. **Managed local node (product path):** one-click activation (**Activar
   Fleet Node** in Panel / **Activar servicio** in Administración) calls the API
   for Fleet issuer metadata (`/fleet/v1/issuer`), generates a local admin
   token, agency id, node id, free loopback port, and SQLite path, and starts
   the bundled `fleet-node.exe` sidecar next to the app (or in the shared
   `target/{release,debug}` directory during development). The node's managed
   default transport is **OpenTunnel** (`FLEET_TRANSPORT=opentunnel`, profile
   `default`, route `fleet`). The desktop waits up to 30 s for `/healthz`,
   persists `fleet-node.json` in the app config directory, and auto-starts the
   node on later launches. Older loopback-only managed configs are migrated to
   a fresh loopback port and OpenTunnel.
2. **Environment override (developer/remote):** setting both
   `LUMON_FLEET_NODE_URL` and `LUMON_FLEET_ADMIN_TOKEN` takes precedence over
   any managed config. A partial pair is treated as not configured. The token
   stays in memory and is never persisted or logged.

In both cases the desktop bridge uses REST admin endpoints and
`GET /fleet/v1/admin/live` with `Authorization: Bearer`. Tokens are never
placed in a URL. The live feed sends a snapshot, deltas, and heartbeats; the
bridge reconnects with bounded backoff and reports honest
Connecting/Online/Reconnecting/Error states. GPS older than 120 s or belonging
to a disconnected courier is marked offline/stale with its timestamp; last
known positions remain drawable only inside the node's ten-minute trail
window. Without a node, the Courier admin keeps **Sin servicio / Solo datos
locales** states and never invents couriers, positions, or metrics.

If a signed-in bearer is available during managed activation, the desktop
also registers the node with Core at `/fleet/v1/nodes/register` and passes the
returned per-node ingest token to the sidecar. If registration is unavailable,
the node still runs; reporting remains pending until a token is configured.
The managed config file holds the local admin token and the node ingest token;
protect it with the user's Windows account ACLs (and disk encryption).

### 3. Fleet Node ↔ Core / courier clients

The Fleet Node is a single-writer agency service. Its complete HTTP/WS
contract and configuration are in [fleet/README.md](../fleet/README.md).

- **Identity boundary:** Core owns courier identity and signs short-lived
  ES256 `fleet-courier-v1` credentials. The node consumes only an issuer
  JWK/JWKS (`FLEET_ISSUER` + `FLEET_JWKS_URL` or `FLEET_ISSUER_JWK`) and never
  generates an issuer key. A managed desktop gets the issuer metadata from
  the API; it does not become the issuer.
- **Courier auth:** `POST /fleet/v1/join` and `/fleet/v1/session` verify the
  Core JWS and an RFC 9449 DPoP proof, including exact issuer, audience,
  agency/node tenancy, `verification=VERIFIED`, scope, time skew, and key
  thumbprint. Sessions are opaque 256-bit tokens stored only as SHA-256,
  valid for at most five minutes and never beyond the credential expiry.
  DPoP replay is persisted and rejected.
- **Invitations:** admins create one-time 256-bit invite tokens (default TTL
  600 s, configurable 1–600 s). Only the create response returns the clear
  token, join URL, and QR data; storage keeps only its SHA-256. The token/QR
  is held in desktop memory only and is cleared on discard, sign-out, session
  clear, or when the invite is no longer active. Couriers join from an
  authenticated Lumon mobile session; there is no manual courier add or
  sample fleet in product builds.
- **Locations:** the node keeps latest positions plus a rolling ten-minute
  `location_samples` trail for the agency map, purged on location batches and
  retention sweeps. Ending a shift or revoking a courier deletes both. Raw GPS
  samples and the trail are never sent to Core.
- **Admin:** admin HTTP and live WebSocket routes require the single
  `FLEET_ADMIN_TOKEN` bearer (constant-time comparison). The WebSocket rejects
  tokens in the URL and checks same-origin/`FLEET_ALLOWED_ORIGINS` when an
  `Origin` is present. The desktop's session-only `role_view` permission
  preview is not multi-user authentication or an OS security boundary; action
  guards live in Rust.
- **Profiles and identity sync:** the agency's name/operator identity is
  published to the node's fleet profile (`PUT /fleet/v1/admin/profile`) and
  exposed through the public capabilities descriptor. Couriers can share or
  withdraw contact, vehicle, service-area, and profile metrics through
  `PUT /fleet/v1/me/profile`; private courier data stays out of the public
  fleet profile.
- **Core reporting:** when `FLEET_CORE_URL` and `FLEET_CORE_TOKEN` are set, a
  relay drains the node's durable outbox to `POST /fleet/v1/ingest` with
  bounded retries. Reports cover membership/shift summaries, incidents
  (description plus explicit report coordinates), audit events, and aggregated
  metrics (a snapshot every 60 s). The node also publishes its public origin to
  `POST /fleet/v1/nodes/origin` so linked couriers can rediscover a changed
  tunnel hostname. Outbox delivery is acknowledged; failures retry.
- **Order KPIs:** the node does not store LUMON order/delivery KPIs. Core
  computes them from real order data, attributed to active Fleet shift
  windows. The desktop reads them from
  `GET /fleet/v1/nodes/{nodeId}/order-metrics?from=&to=` using the signed-in
  bearer (30-day window, refreshed about once a minute). If Core is
  unreachable, Reportes shows them as unavailable rather than inventing
  numbers.

### 4. Desktop ↔ GitHub Releases (signed updater)

- The updater polls `manifest.json` + `manifest.sig` from the configured
  release URLs. Defaults point to GitHub's
  `releases/latest/download/manifest.json` and the matching `manifest.sig`.
  Development/test overrides are `LUMON_UPDATE_MANIFEST_URL`,
  `LUMON_UPDATE_SIGNATURE_URL`, and `LUMON_UPDATE_INSTALL_ROOT`, honored only
  in debug builds.
- `manifest.sig` is an Ed25519 signature over the exact manifest bytes. The
  app embeds only the public key in `src/updater/verify.rs`; the private key
  is a GitHub Actions secret (`UPDATE_SIGNING_KEY`), never in this repository.
- Manifest schema 1, channel `stable`, version semver, and `windows-x64`
  artifacts (`desktop` and `fleetNode`) are validated. Artifact URLs must be
  HTTPS (loopback HTTP is accepted only for local tests); each artifact needs
  a 64-hex SHA-256 and non-zero size. Only a strictly newer version is offered
  (no downgrades).
- Downloads are size-capped and hashed while streaming into
  `%LOCALAPPDATA%\Lumon\staging`. An update is reported ready only after each
  artifact's SHA-256 and exact size match; artifacts are re-verified before
  activation, and failed staging is discarded. Nothing is committed from a
  partial or mismatched download.
- Accepting a prepared update commits `versions/<version>/` with both
  `lumon-desktop.exe` and `fleet-node.exe`, writes `update-state.json` with
  `current`, `previous`, `pending`, `attempts`, and `confirmed`, and spawns a
  detached `--update-helper` process that relaunches after the old process
  exits. The root `lumon-desktop.exe` is a stable launcher that reads the
  state and starts the active version.
- The new version records an attempt and confirms after setup. If it crashes
  before confirming, the next launch rolls back to the previous version.
  Config, SQLite databases, and sessions live outside the versioned install
  directory and are untouched by an update. Downloaded paths, progress, and
  errors are session-only; `auto_check` is the only persisted updater
  preference. `update.log` contains local launcher/helper diagnostics only.
- The updater is Windows-only; non-Windows builds report that automatic
  updates are unavailable.

### 5. Maps, images, and geocoding

- `src/map_tiles.rs` defines four raster basemap layers:
  - **Mínimo** and **Oscuro:** Esri World Light/Dark Gray Canvas.
  - **Calles:** Esri World Street Map.
  - **OpenStreetMap:** the standard `tile.openstreetmap.org` renderer.
- Tiles are requested one zoom level above the logical zoom for 2× density
  (Esri layers top out at logical zoom 15; OpenStreetMap at 18). Attribution
  is displayed for the active layer from `MapLayer::attribution()`:
  `Esri, HERE, Garmin, © OpenStreetMap contributors, and the GIS user
  community` (Mínimo/Oscuro), the longer `Sources: Esri, HERE, Garmin, USGS,
  Intermap, INCREMENT P, NRCan, Esri Japan, METI, Esri China (Hong Kong), Esri
  Korea, Esri (Thailand), NGCC, © OpenStreetMap contributors, and the GIS User
  Community` (Calles), or `© OpenStreetMap contributors` (OpenStreetMap).
- `src/map_cache.rs` persists public tiles under
  `%APPDATA%\lumon-desktop\map-cache\<layer>\<z>\<x>_<y>.tile` (or the
  platform cache fallback). Paths contain only layer keys and numeric tile
  coordinates; user input never reaches the filesystem. Each tile is capped
  at 2 MiB and written via a sibling temp file plus rename. The cache holds
  public map imagery, not user data, and lets recent areas render offline.
- The bundled `assets/photos/map-limon.webp` (OpenStreetMap z14 tiles cropped
  for Limón) is the offline/headless fallback; interactive map surfaces use the
  live tile layer.
- Geocoding uses `https://nominatim.openstreetmap.org/search` (country code CR)
  for user/business address search. Device location uses the Windows
  Geolocator permission flow. User location is stored only in local prefs;
  the map panel shows distance from that point.
- Map settings persist in local prefs: layer, auto-fit detail, courier follow
  mode, and trail refresh interval (5 s, 8 s, 20 s, or manual refresh; default
  8 s). Tiles are fetched center-out in parallel (bounded pool) and cached
  parent/child tiles are painted while exact tiles load.

## Data ownership and local files

LUMON Desktop distinguishes session-local, persisted local, and node/Core data.

| Data | Where it lives | Persistence and notes |
|---|---|---|
| Cart, active order, chat messages, addresses, open modals, filters, role preview, update progress | In-memory `State` | Session-only; never written by prefs. |
| Theme, appearance, motion, user location, sort, favorites, onboarding, map layer/detail/follow mode/refresh, `auto_update` | `%APPDATA%\lumon-desktop\prefs.txt` | Local prefs; skipped in `--snap`/`--script` runs. |
| Local merchant businesses/catalog and legacy local Fleet console records | `prefs.txt` | Sanitized and capped; legacy manual courier/sample keys are ignored on load. |
| Cloud bearer token | Windows Credential Manager (`lat.pymeshub.desktop` / `api-bearer`) | OS-encrypted for the signed-in Windows user; cleared on sign-out. Legacy `cloud-token.txt` is migrated once and deleted. |
| Local fallback accounts/session/outbox | `%APPDATA%\lumon-desktop\accounts.txt`, `session.txt`, `email-outbox.txt` | Headless/tests/local fallback; no SMTP or backend secrets. |
| Managed Fleet Node config | `%APPDATA%\lumon-desktop\fleet-node.json` | Admin token, ids, port, DB path, OpenTunnel settings, optional Core ingest token. Private local file. |
| Managed Fleet Node database | `%APPDATA%\lumon-desktop\fleet-node.sqlite3` (plus WAL/SHM) | SQLite WAL, one writer; node retention; no GPS history older than ten minutes. |
| Fleet Node process log | `%APPDATA%\lumon-desktop\fleet-node.log` | Launcher/sidecar output; no invite tokens or admin tokens should be logged. |
| Stable OpenTunnel identity | `%APPDATA%\lumon-desktop\opentunnel-data\` | Managed node pins XDG data/config/state here so the tunnel hostname stays stable. |
| Map tile cache | `%APPDATA%\lumon-desktop\map-cache\` | Public raster tiles only; per-tile 2 MiB cap. |
| Catalog cache | `%APPDATA%\lumon-desktop\catalog-cache\` | API catalog JSON (8 MiB cap, 12-hour TTL) and cached remote media (2 MiB per image cap). |
| Versioned app installs | `%LOCALAPPDATA%\Lumon\` | Root `lumon-desktop.exe` launcher, `update-state.json`, `versions/<version>/`, `staging/`, `update.log`. Override with `LUMON_UPDATE_INSTALL_ROOT` for dev/tests. |
| Fleet Node operational data | Node's `FLEET_DB_PATH` (standalone) or managed path above | Members, devices, invites, sessions, shifts, latest location + 10-minute trail, incidents, audit, outbox, events, idempotency, DPoP replay. |
| Core reports and order KPIs | LUMON Core (external) | Structured reports/metrics only; raw GPS and ten-minute trail never leave the node. Core report retention defaults to 90 days (configurable per node within 7–365 days). |

## Known boundaries and non-goals

- **Not included:** LUMON Core, the LUMON API backend source, the mobile app,
  the web app, or deployment credentials for any of them. A fully standalone
  deployment needs a compatible Core service for courier credentials, issuer
  metadata, optional node registration/ingestion, and order KPIs.
- **Platform:** only Windows x64 is supported and released. Some modules carry
  non-Windows path fallbacks, but builds/releases/updates for other platforms
  are not promised.
- **Fleet Node security limits:** TLS is provided by OpenTunnel or an
  operator-managed reverse proxy; the node's own listener is HTTP. Admin auth
  is one env-configured bearer token, not a multi-user RBAC system; the desktop
  permission preview is a UI preview only. Core revocation-feed polling is not
  implemented (local revocation is immediate); per-device rate limiting is not
  enforced beyond batch caps and bounded live channels.
- **SQLite is not encrypted by the app:** protect the DB, WAL/SHM files, and
  backups with OS permissions and volume encryption. Do not place WAL on a
  network filesystem.
- **No fake product data:** when a service is unconfigured or unreachable, the
  UI uses explicit disabled/unavailable/error states rather than fabricated
  couriers, metrics, positions, orders, or reviews.
- **Source-available terms:** see [LICENSE](../LICENSE) and
  [NOTICE.md](../NOTICE.md). Contributions must be compatible with those terms.
