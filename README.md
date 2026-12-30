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
- **Download (Windows x64, single self-contained `.exe`):**
  [`lumon-desktop.exe`](https://github.com/otnel/lumon-desktop/releases/latest/download/lumon-desktop.exe)
  from the [latest GitHub Release](https://github.com/otnel/lumon-desktop/releases/latest).
  The executable includes the Fleet Node sidecar.
- **Current version:** `0.5.1` (root `Cargo.toml`); release notes are in
  [`CHANGELOG.md`](CHANGELOG.md) and [`docs/RELEASING.md`](docs/RELEASING.md).
- **Supported platform:** Windows x64 (Windows 10/11, MSVC toolchain). Linux
  and macOS builds are not supported release targets.
- **Documentation index:** [`docs/README.md`](docs/README.md)

**Jump to:** [Architecture](#architecture) · [Screenshots](#screenshots) · [Quick start](#quick-start) · [Features](#features) · [Fleet Node](#fleet-node-one-click) · [Documentation](#documentation) · [License](#license)

## Architecture

```mermaid
flowchart LR
  subgraph Desktop["LUMON Desktop · Rust + Rune"]
    UI["Cliente · Negocio · Courier admin"]
    Catalog["Live catalog + disk cache"]
    Orders["Cart · checkout · orders"]
    FleetConsole["Fleet console"]
    Updater["Signed updater"]
  end

  subgraph Core["LUMON Core"]
    API["Auth · catalog · orders · fleet issuer"]
    Media["Media storage"]
  end

  subgraph Services["Local sidecar and external services"]
    Node["Fleet Node · Axum + SQLite"]
    Maps["OSM / Esri tiles · Nominatim"]
    Releases["GitHub Releases · manifest + signature"]
  end

  UI --> Catalog
  UI --> Orders
  UI --> FleetConsole
  Catalog -->|"REST catalog"| API
  Catalog -->|"cached images"| Media
  Orders -->|"REST checkout"| API
  FleetConsole -->|"REST + WebSocket"| Node
  Node -->|"events"| FleetConsole
  Node -->|"register + ingest"| API
  Catalog --> Maps
  Updater -->|"HTTPS + Ed25519"| Releases
```

## Screenshots

Captured from the Windows desktop app against the live LUMON API.

### Cliente marketplace

| Inicio | Explorar |
|---|---|
| ![Inicio de LUMON Desktop](docs/screenshots/home.webp) | ![Explorar](docs/screenshots/explore.webp) |

![Ventana de producto](docs/screenshots/product-modal.webp)

### Fleet Node (Courier admin)

| Panel | Couriers |
|---|---|
| ![Panel de agencia](docs/screenshots/fleet-panel.webp) | ![Couriers del nodo](docs/screenshots/fleet-couriers.webp) |

| Invitaciones | Administración |
|---|---|
| ![Invitaciones del Fleet Node](docs/screenshots/fleet-invites.webp) | ![Administración del Fleet Node](docs/screenshots/fleet-admin.webp) |

## Demo

https://github.com/user-attachments/assets/db6ce976-74db-44ad-a38f-89b44e2130c8

The clip shows the update prompt and the lens restart sequence that reveals the
interface after accepting a signed update.

## Quick start

Windows x64 with the Rust MSVC toolchain:

```powershell
cargo run --release
```

For the Fleet console, build `fleet-node.exe` beside the desktop binary. Full
prerequisites, tests, packaging and development overrides live in
[`docs/BUILDING.md`](docs/BUILDING.md).

## Documentation

| Document | What it covers |
|---|---|
| [`docs/README.md`](docs/README.md) | Documentation index, baseline, and privacy/security links. |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Components, trust boundaries, auth/Fleet flows, maps, updater, local files. |
| [`docs/BUILDING.md`](docs/BUILDING.md) | Windows prerequisites, builds, tests, snapshots, development overrides. |
| [`docs/SELF_HOSTING.md`](docs/SELF_HOSTING.md) | Fleet Node deployment, issuer/JWKS, Core boundaries, OpenTunnel/TLS, retention. |
| [`docs/RELEASING.md`](docs/RELEASING.md) | Version/tag rules, signing key, manifest build, release assets, rollback. |
| [`fleet/README.md`](fleet/README.md) | Fleet v1 HTTP/WebSocket wire contract, profile endpoints, configuration, CLI. |
| [`scripts/README.md`](scripts/README.md) | Perf script and release manifest signing. |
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

- **Inicio (map home, default):** full-bleed live tile map centered on the
  user's saved location (persisted `location=` area), with every located
  business plotted at its real registered `lat`/`lng` as an accent marker and a
  minimal floating card listing businesses sorted by distance (minimizable to a
  compact reopen pill and back). Clicking a
  business in the card or on the map shows its products inside the card;
  product rows open the shared product window. A Mapa / Catálogo toggle keeps
  the classic discovery feed one click away (with a Mapa button to return).
  The card, legend, attribution, zoom and recenter controls overlay the map.
- **Catálogo (classic feed):** compact, bounded discovery home with a hero,
  global search and location pill, catalog-derived categories (only non-empty
  ones), "Para ti" picks derived from favorites and orders, "Vuelve a pedir",
  the session-local "Vistos recientemente" strip (max 8, hidden when empty),
  distance-sorted nearby businesses, a bounded product grid with sort,
  favorites, and quick-add, each section handing off to Explorar or a
  storefront.
- **Global search:** accent-folded scored ranking (`name` → name prefix → word
  prefix → contains → category → business → sector) backed by a shared catalog
  index. Inicio and Explorar share product counts, filters and ordering.
  Within each relevance rank, closer businesses come first when a location
  is set. If filters hide every match, remove them in one step while keeping
  the search text, sort and layout. Recent searches are session-local
  (max 6, deduplicated).
- **Explorar:** always-visible catalog search, a photo grid with favorites and
  quick-add, and a compact list for comparing prices. Switching layouts keeps
  the current filters and loaded page. The business selector lets you search
  or browse every match. Use Down from the search field, Home or End to move
  through the list, and Enter to choose a business. The collapsible column
  also offers categories, price bands (`< ₡2.000`, `₡2.000–₡5.000`,
  `> ₡5.000`), distance bands (`≤ 1 km`, `≤ 3 km`), and sort options
  (Relevancia, Precio ↑, Precio ↓, Distancia, Calificación). Remove active
  filters individually or together. “Cargar más” loads up to 24 more items.
- **Storefronts:** dedicated business pages with banner, real metadata,
  storefront search, category chips, bounded product grid with load-more, and
  a back control restoring the previous view.
- **Business availability:** the server-computed `isOpen` flag from
  `businesses.list` is cached with the catalog and shown as **Abierto** /
  **Cerrado** on home business cards, the home business hero slide, the
  Explorar business list, storefront banners and the product window. A legacy
  cache without the flag omits the status instead of guessing.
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
- **Launch, auto-entry and location gate:** every launch opens the branded
  landing cover; a restored signed-in session auto-enters the app after a brief
  landing (`landing::step_auto_entry`, 1.15 s). Accounts without a saved
  location get a clean full-window gate: first only the centered address input
  on the plain canvas; Enter/Buscar transitions to a full-window interactive map
  with a floating glossy liquid-glass address box. A resolved search centers and
  pins the map and can be confirmed with Enter or "Usar"; clicking the map picks
  a point and autosaves; either path enters the app with the location saved.
  Saved locations skip the gate.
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
- **Couriers:** node roster with shared courier profile summaries (name, member
  ID, cédula, vehicle and plate when shared), active
  shifts, latest position state, device sessions, and selection for the map.
  Active couriers can be revoked (closing access, devices, sessions and the
  active shift with a confirmation and reason); revoked couriers stay listed
  with a permanent **Eliminar del Fleet Node** action, also available from the
  selected-courier detail in Panel. Deletion removes the member, shared
  profile, devices, sessions, shifts and location trail from the node while
  keeping incidents (detached) and the audit record, and lets the same courier
  join again with a fresh invitation.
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
  identity document (cédula), contact, vehicle/plate, service area, and metrics
  via `PUT /fleet/v1/me/profile`. Profile updates are broadcast as
  `member.profile_updated` events so the console refreshes live.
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
  Geolocator permission flow (denied/unavailable states shown inline). Its map
  is interactive for every role: drag to pan, mouse wheel or the +/− controls to
  zoom, and click to pick coordinates (empty labels get a placeholder and an
  optional Nominatim reverse geocode).
  Distances use haversine from the chosen point; when unset the UI reads
  "Sin ubicación" / "Elegir ubicación". Courier admin can also change the
  agency location.
- **Post-login location gate:** signed-in accounts with no saved location pass
  through the clean two-stage gate described above (centered input -> full map
  with liquid-glass box), with the same Nominatim geocoding, click-to-pick,
  attribution and tile cache as the modal; a saved location skips the gate.
- **Tile-backed maps:** four raster layers - Esri **Mínimo** (default), Esri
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
- **Business profiles (Negocio and Courier admin):** choosing either role in
  registration reveals `auth-business` with its contract details (Negocio:
  razón social, cédula jurídica, teléfono, dirección comercial; Courier admin:
  nombre de la agencia, cédula jurídica, teléfono, zona de cobertura) plus the
  required `auth-verify` consent to verify those details for the profile
  contract. Details are recorded as pending in `contract-requests.txt` for
  local and cloud sign-ups until the API exposes contract fields; Cliente
  registrations skip this block. Provider buttons (Google, Apple, Passkey) always
  sit below the email/password form and actions in the pinned auth footer.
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
- **Ajustes:** full-page preferences layout with an inner left navigation
  (Volver a la app, search, grouped sections: Preferencias, Mapa, Rendimiento,
  Actualizaciones, Seguridad, Perfil, Sesión, Atajos, Datos) and a right
  content pane showing the active section as a group title plus one rounded
  card of label/description rows with right-aligned controls and hairline
  dividers. Preferencias includes appearance, motion, **font picker**
  (Space Grotesk default; searchable list of bundled + installed system fonts with
  variant counts and a per-weight preview strip for the active family, applied
  instantly and persisted as `font_family`), and style; Mapa
  (layer, follow mode, initial detail, refresh interval, user location),
  Rendimiento (Automático / Solo CPU renderer preference and live CPU/GPU
  status from the active adapter, applied on restart), Actualizaciones
  (current version, check, progress, auto-update toggle), Seguridad,
  perfil/sign-out, sesión (reset filters, clear cart, and explicit confirmation
  dialogs for resetting preferences and clearing session data), atajos,
  datos/credits, Experimental (Rune Lab tiles + persisted layer toggles) and
  Desarrollador (persisted developer HUD + token strip).
- **Rendering:** Rune's CPU-first policy is used explicitly: the app opens on
  the CPU painter, hands over to a hardware GPU when available, and stays on
  the CPU on GPU-less Windows machines (no WARP-only handover). "Solo CPU"
  forces `CpuFirst::Only` on the next launch (`renderer=cpu` in prefs); the
  update transition falls back to an instant cut when no GPU compositor runs.
- **Persistence:** theme, appearance, motion, interface font family, renderer
  preference, user location, map layer/detail/auto-fit/refresh, sort,
  favorites, onboarding, auto-update, local merchant records, and local Fleet
  console records persist in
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

- **Seven matte themes:** **Carbón** (`Mono`, default; warm charcoal
  `#121110`, surface `#1B1918`, hover/active `#262321`, cream ink `#F5F2EB`;
  light paper `#F7F5F0` / `#FFFFFF`), **Crema** (`Color`), **Matcha**
  (`Emerald`), **Terracota** (`Sunset`), **Café** (`Violet`), **Cobalto** (`Cobalt`, deep
  matte cobalt blue) and **Gris** (`Gray`, neutral white/black/gray surfaces
  and ink, no warm tint), each with dark
  and light appearance (**Apariencia**: Sistema / Claro / Oscuro). Stable enum
  variants, option keys (`theme-mono|color|emerald|sunset|violet|cobalt|gray`),
  `ThemeStyle::ALL` order runs Mono -> Color -> Emerald -> Sunset -> Violet ->
  Cobalt -> Gray and `next()` cycles through all seven; aliases `carbon`, `crema`, `matcha`,
  `oliva`, `terracota`, `cafe`, `cobalt`/`cobalto`/`azul`/`ultramar`,
  `gris`/`gray`/`neutral`/`blanco`/`negro` are accepted
  in the command palette, env and persistence (legacy `ultramar` now resolves to
  Cobalto). All seven default to the **Terracota**
  accent (dark `#CC4A12`, hover `#C7440D`, press `#B83B09`; light `#C2410C`,
  `#A8360A`, `#8F2D07`; white `on_accent`), with warm semantic status palette
  (amber warning, sage/olive success, warm red danger, warm blue info; 10%
  alpha soft tints) and secondary text `#B8AFA4` dark / `#645B53` light.
  Palettes are OKLCH-anchored with warm tinted neutral ladders, >=4.5:1
  text/status contrast and >=3:1 focus/control boundaries across every
  toast/surface/tint combination (enforced by `theme::contrast_tests`). All seven
  are visible as radios in onboarding; Ajustes selects them from a compact
  **Tema** dropdown button, with a live reduced warm Rune aurora theme preview.
- **Accent customization:** `theme::AccentStyle` adds eight curated accents,
  all validated by
  `theme::contrast_tests::every_accent_meets_contrast_across_themes_and_appearances`
  across all seven themes × dark/light: **Terracota** (default; `terracota`;
  dark `#CC4A12` / light `#C2410C`; white ink), **Cobre** (`cobre`; `#B06131` /
  `#A65324`; white ink), **Cayena** (`cayena`; `#CE443A` / `#B3261E`; white
  ink), **Azafrán** (`azafran`; dark `#E0A12E` with dark ink `#241503` / light
  `#855600` with white ink), **Oliva** (`oliva`; dark `#7E9B4E` with dark ink
  `#12170A` / light `#4F6B2A` with white ink), **Vino** (`vino`; `#C0486C` /
  `#8F2947`; white ink), **Cobalto** (`cobalto`; `#3B6EEA` / `#2557C7`; white
  ink; cobalt blue) and **Gris** (`gris`; dark `#DCDCDC` with `#111111` ink /
  light `#171717` with white ink; neutral black/white/gray). Each supplies `accent`, hover/press, `accent_text`,
  `accent_soft`/`accent_wash` (16%/9% dark, 12%/8% light), `accent_border`,
  `accent_indicator`, `on_accent` and `focus`. `theme::tokens(dark, style)`
  stays the default Terracota palette (Gray uses its neutral ink and Gray base
  accent); `theme::tokens_with_accent(dark, style,
  accent)` drives `view::view`; `theme::accent_swatch(dark, accent)` feeds
  pickers. `State.accent` (default Terracota) and `State::set_accent` update
  all buttons, indicators, cart count, badges, focus and theme preview
  instantly; persistence stores `accent=<key>` (`AccentStyle::key()`/`from_key()`
  with aliases), and the command palette exposes `Usar acento <label>` actions
  with keywords. Ajustes → Preferencias uses compact **Tema** and **Color de
  acento** dropdown buttons (`settings-theme-dropdown`,
  `settings-accent-dropdown`) inside the Estilo block. Each opens an anchored
  menu at the window root (`theme-dropdown-menu`, `accent-dropdown-menu`) with
  option keys `theme-mono`, `theme-color`, `theme-emerald`, `theme-sunset`,
  `theme-violet`, `theme-cobalt`, `theme-gray` and `accent-terracota`,
  `accent-cobre`, `accent-cayena`, `accent-azafran`, `accent-oliva`,
  `accent-vino`, `accent-cobalto`, `accent-gris`; clicking outside
  (`settings-dropdown-dismiss`) closes the menu. Flat settings
  cards/controls use hairlines and no drop shadow. "Restablecer tema" and Preferences reset
  restore Terracota.
- **Frame pacing + reachable rails:** ambient animation is capped at 60 fps
  (`AMBIENT_FPS = 60.0`, unfocused 15 Hz) while Rune steered pacing keeps
  scrolling, navigation and direct interaction at the display refresh rate
  (120 Hz on 120 Hz panels, 60 Hz on 60 Hz panels); the developer HUD shows the
  measured live drawn-frame rate. Horizontal shelves (categories, businesses,
  offers, picks, recent, reorder, storefront categories, active filters) scroll
  with wheel or trackpad gestures (vertical translates to horizontal), mouse
  drag and accessible header prev/next buttons (`ui::rail_nav`). Page and panel
  scrollers (Home, Explore results, Storefront, Favorites, Settings, merchant
  pages, product window, cart/fulfillment/payment/review/done, orders,
  tracking) keep 32 px bottom padding so bottom rows and prices are never
  clipped; Explore mounts a single opaque view per navigation.
- **Warm matte editorial UI:** surfaces are matte and opaque with 1 px
  hairlines, user-selectable accents (default Terracota) and soft warm-black
  `theme::shadow(t)` (dark alpha 0.44 / light 0.12); radii are cards 18,
  popovers 20, panels 22, dialogs 26, controls 12. The sidebar keeps its fixed
  composition (brand slot, nav, profile, version line) and stays transparent
  over the canvas/root aurora (same tone as the surrounding shell, no fill or
  right divider), with `control_strong` active pill + 3 px `accent_indicator`
  rail, flat BEACON SVG, neutral avatar and accent active badge; the workspace
  `panel_shell` is the subtly differentiated opaque `workspace` surface
  (`canvas.mix(panel, 0.55)`) with a 1 px hairline and soft ambient shadow.
  Settings section cards, theme swatches, preview and pills are flat hairlines
  with no drop shadow so nothing is clipped by the settings scroll viewport. Product and
  business cards (`marketplace_ui.rs`, `PRODUCT_CARD_W=212`,
  `PRODUCT_CARD_H=238`, `PRODUCT_PHOTO_H=132`) are opaque `panel` cards with
  radius 18, inset 6 px radius-10 photo, 32 px glass-style heart (accent fill
  when saved) and quick-add/options circle on the photo, name/business·category/
  price below with an `accent_text` options label ("N opciones ›") or chevron
  (no meta divider; Explore/Storefront virtual grids share `PRODUCT_CARD_H`);
  offer cards are 108 px high and pick cards 104 px high with opaque `panel`;
  the Home hero is 192 px wide (144 compact) with a 50/50 copy/photo split,
  reduced warm aurora under a veil, amber dot + "SELECCIÓN DEL BARRIO", DISPLAY
  38/40, primary accent "Ver producto →" CTA (default Terracota), warm
  "Explorar" secondary, translucent `canvas` 62% price pill with hairline
  bottom-left over the photo and glass-style circular arrows/counter/dots with
  accent active dot; the storefront banner uses a warm-black scrim. Search is a
  48 px flat matte panel with hairline (no shadow), `/` keycap and sliders
  filter button on the right (Enter submits; the filter button opens Explorar
  with filters visible). No accent glow shadows on primary buttons, cart badge,
  toggles, selected chips or theme swatches; titlebar Comandos/Avisos/Carrito
  capsules are flat opaque `control` fill + `panel_border` hairline (no
  shadow), the Ctrl K keycap is flat and the command palette top line is a flat
  1 px hairline (no accent glow). Onboarding band has no radial glow or conic
  sheen; the landing wordmark has no text shadow and landing glow loops honor
  Reduce Motion.
- **Warm aurora + flat brand:** the Rune Craft Layer is now two active,
  prewarmed `ElementShader`s (`rune_fx::shader_specs()` returns two specs): the
  reduced warm `aurora` with soft linear-light ribbons and grain (optional
  `Live` pointer), used at reduced warm intensity on landing, onboarding,
  settings preview, home hero and app ambience, and `liquid_glass`
  (`src/fx/liquid_glass.wgsl`), a theme-tinted glossy liquid surface used only
  by the floating address box on the location gate's full map; all Rune shaders
  keep token-fill fallbacks and settle under Reduce Motion. Metallic/gamer
  effects are gone from visible UI:
  `metal_frame`, `holo_text` and `plastic` are passthroughs returning their
  element unchanged, liquid-metal orb/spec code is removed, `brand_orb` (name
  kept) is a flat theme-tinted BEACON SVG icon only (no circle, shader, shadow
  or animation), and the legacy `src/fx/{liquid_metal,metal_ring,holo_text,
  plastic}.wgsl` files are unused and not compiled in. `BackdropBlur` remains
  only on modal/palette scrims (sigma 10), the theme-preview/lab glass tile
  (only while `experimental_glass` is on) and the location-gate floating
  address box; cards, rails, search, popovers,
  toasts and settings cards are opaque matte. Shared primitives in `src/ui.rs`,
  `src/marketplace_ui.rs` and `src/merchant_ui.rs` carry icon caps, count
  chips, medallion empty states, hover rails, `chip_row` quick-chip selection
  (solid warm cream in dark / charcoal in light with canvas ink; filter rows
  and choice pills keep `accent_soft` + `accent_text` + `accent_border`) and
  token swatches.
- **Ajustes → Experimental y Desarrollador:** Experimental ships a four-tile
  Rune Lab gallery (`settings-exp-preview-aurora|glass|metal|wow`) and persisted
  layer switches for Campo aurora Rune, Cristal y desenfoque, Cristal cálido
  ("Superficies mate y marca plana con luz cálida, sin reflejos metálicos") and
  Contraste editorial ("Más profundidad y movimiento en auroras y acentos
  Rune"), all ON by default; keys stay `settings-exp-*`/`experimental_*`.
  Desarrollador adds the persisted `developer-hud` overlay (default OFF;
  theme/mode/GPU/active layers "Aurora · Cristal · Cálido · Contraste" —
  `experimental_wow` is "Contraste" while its lab tile stays "Wow"/"Sombra
  cálida" — measured live fps and honest dash when idle),
  version/renderer/theme read-outs, live fps, the "Ritmo de cuadros"
  `60 fps · 120 Hz · 15 Hz` row and a live token colour strip. The theme preview
  reflects the selected accent and its glass chip only blurs when
  `experimental_glass` is on.
- **Tipografía:** Space Grotesk (SIL OFL 1.1) is the default UI family — a warm
  geometric sans with a variable 300–700 weight range that gives the app a
  cozier, finished voice; OpenMono (Regular, Medium, SemiBold, Bold, ExtraBold)
  and Inter remain bundled. **Ajustes > Preferencias > Fuente** opens a
  searchable picker with the bundled families (Space Grotesk, OpenMono, Inter)
  and installed system fonts. Choosing a family applies it immediately and
  persists `font_family` for the next launch.
- **Quiet Interface:** one page title, one section title, hierarchy from size
  and weight, one accent action per region, quick chips via
  `marketplace_ui::chip_row` and other selected controls using `accent_soft` +
  `accent_text` + `accent_border`, interactive boundaries `control_border`,
  matte opaque surfaces with 1 px hairlines and soft warm ambient shadows,
  user-selectable accents (default Terracota), shared primitives in `src/ui.rs`,
  `src/marketplace_ui.rs`, and `src/merchant_ui.rs`, and 60 fps ambient +
  display-refresh SNAPPY micro-interactions that respect Reduce Motion. See
  [`DESIGN.md`](DESIGN.md).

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
The repository is one Cargo workspace with a single root `Cargo.lock`: the
desktop crate uses Rust edition 2024, while the four `fleet/crates/*` crates
use edition 2021 and share the same lockfile.

## Build, run, and test

From the repository root:

```powershell
# Smooth production build (recommended for real use)
cargo run --release

# Optimized dev profile (crate opt-level 1, dependencies opt-level 2)
cargo run
```

For the Courier admin Fleet console, build the sidecar into the shared
`target\release` directory next to the desktop binary:

```powershell
cargo build --release --locked -p fleet-node
cargo build --release --locked -p fleet-cli   # optional operator CLI
```

The published `lumon-desktop.exe` is self-contained: release builds embed
`fleet-node.exe` through the `bundled-sidecar` Cargo feature and extract a
hash-verified copy under `%APPDATA%\lumon-desktop\sidecar\` when the managed
local node starts. Source builds can still place `fleet-node.exe` beside
`lumon-desktop.exe`; during development `cargo build -p fleet-node` puts it in
`target\debug\fleet-node.exe` beside the debug desktop binary. The managed node
also honors `LUMON_FLEET_NODE_BIN` and searches the executable's directory and
ancestors (including legacy `fleet\target\{release,debug}` folders). See
[`docs/BUILDING.md`](docs/BUILDING.md).

Tests and checks:

```powershell
cargo test --locked
cargo test --locked --workspace --exclude lumon-desktop
cargo clippy --all-targets --locked
cargo clippy --workspace --exclude lumon-desktop --all-targets --locked
cargo fmt --all -- --check
```

### Test fixtures and visual checks

The production/dev binary ships no built-in demo catalog or snapshot scenes:
named scenes, synthetic catalog records, and demo merchant/agency data live
only under `#[cfg(test)]` and are compiled into the test harness. UI behavior,
modal dismissal, navigation, checkout, and Fleet flows are verified through
`cargo test` with the Rune `Runtime` headless harness. The legacy
`scripts/perf-scroll.json` script expects the `home-scroll` marketplace view
and cannot run until a fixture or live API catalog is present; report any
performance check that was not run instead of claiming a result. See
[`scripts/README.md`](scripts/README.md).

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
| `LUMON_API_URL` | LUMON API base URL. Default `https://api.pymeshub.lat`. Used for auth, registration, user roles, live catalog, merchant data, Fleet issuer/registration, and order KPIs. |
| `LUMON_WEB_URL` | Public web origin for Apple/passkey handoffs and the passkey security link. Default `https://lumon.sh`. |
| `LUMON_FLEET_NODE_URL` | Developer/remote Fleet Node base URL (or full `/fleet/v1/admin/live` WebSocket URL). Must be paired with `LUMON_FLEET_ADMIN_TOKEN`; a partial pair is ignored. Takes precedence over a managed local node. |
| `LUMON_FLEET_ADMIN_TOKEN` | Fleet admin bearer token for the env override. Sent only in the `Authorization` header; memory-only, never persisted or logged. |
| `LUMON_FLEET_NODE_BIN` | Explicit path to `fleet-node.exe` for managed local activation. |
| `LUMON_UPDATE_MANIFEST_URL` | Updater manifest URL override (default GitHub Releases `.../releases/latest/download/manifest.json`). |
| `LUMON_UPDATE_SIGNATURE_URL` | Updater signature URL override (default `manifest.sig` next to the manifest). |
| `LUMON_UPDATE_INSTALL_ROOT` | Overrides `%LOCALAPPDATA%\Lumon` for updater tests/development. |
| `LUMON_UPDATE_AVAILABLE` | Development prompt flag for the update UI; not a substitute for a verified update. |
| `LUMON_INSTANCE_ID` | Debug-only single-instance id; lets a preview build run alongside another dev/installed copy. Release builds keep the fixed `lumon-desktop` id. |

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

- Production builds ship no bundled businesses or products. An interactive
  session fetches the live LUMON catalog from the API (`businesses.list` and
  `products.byId` with option groups and image URLs), caches it under
  `%APPDATA%\lumon-desktop\catalog-cache\` with a 12-hour TTL, and uses the
  cached catalog on the next launch while refreshing when stale. Favorites,
  cart lines, orders, product views, and merchant drafts are remapped when the
  live base changes. Local merchant businesses and products are appended
  through the same runtime catalog overlay. Unit tests use synthetic
  `#[cfg(test)]` fixtures; they are not compiled into the application binary.
- If the API is unreachable and no cached catalog exists, the app shows an
  honest loading/error state instead of invented products; a valid cached
  catalog can still render offline. The stored session is kept with the last
  local profile and retried later; sign-in, registration, catalog loading,
  checkout, and cloud merchant reads surface explicit connection errors.
- Headless runs and unit tests use the deterministic local account fallback and
  synthetic `#[cfg(test)]` catalog fixtures; production builds have no bundled
  catalog data. Interactive maps use network tiles with a persistent disk cache,
  so recent areas can render offline.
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
| `%APPDATA%\lumon-desktop\fleet-node.json` | Managed local node config: admin token, ids, port, DB path, OpenTunnel settings, optional Core ingest token. Protect this file; it never contains the database encryption key. |
| Windows Credential Manager (`lat.pymeshub.desktop` / `fleet-db-key`) | Optional managed-node database encryption key, created only when **Administración → Protección de datos** is enabled; encrypted by Windows. |
| `%APPDATA%\lumon-desktop\fleet-node.sqlite3` (+ WAL/SHM) | Managed node SQLite database; no GPS history older than 10 minutes. Plaintext unless opt-in **Protección de datos** (SQLCipher) is enabled. |
| `%APPDATA%\lumon-desktop\fleet-node.log` | Managed node process output. |
| `%APPDATA%\lumon-desktop\opentunnel-data\` | Stable managed OpenTunnel identity/config/state. |
| `%APPDATA%\lumon-desktop\map-cache\` | Persisted public raster tiles. |
| `%APPDATA%\lumon-desktop\catalog-cache\` | API catalog JSON (8 MiB cap, 12-hour TTL, keyed by API base) and cached remote media (2 MiB per image cap). |
| `%APPDATA%\lumon-desktop\accounts.txt`, `session.txt`, `email-outbox.txt`, `contract-requests.txt` | Local fallback auth store (headless/tests/local fallback) and pending Negocio / Courier admin contract-verification records (tabs: email, role, org, tax id, phone, area, status, timestamp). |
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

**Protección de datos (opt-in):** in **Administración** press **Proteger mis
datos**. The desktop generates the SQLCipher key, stores it in Windows
Credential Manager, restarts the sidecar (key over stdin) so the node encrypts
the existing database in place, and shows plain-language states ("Activada",
"Sin cifrar", key lost, retry). No key, path or technical term is shown to the
admin. A lost key cannot be recovered; the app offers **Empezar de nuevo**
keeping the old files renamed (never deleted), and **Desactivar protección**
decrypts in place with confirmation.

Developers can override with `LUMON_FLEET_NODE_URL` +
`LUMON_FLEET_ADMIN_TOKEN`. Without a node the console keeps honest "Sin
servicio" / "Solo datos locales" states. Packaging must place `fleet-node.exe`
beside `lumon-desktop.exe`; see [`fleet/README.md`](fleet/README.md) and
[`docs/SELF_HOSTING.md`](docs/SELF_HOSTING.md).

## Release and updates

`Cargo.toml` is the version source. Current version: `0.5.1`; official releases
(`v0.5.0`, `v0.4.0`, `v0.3.3`, `v0.3.2`, `v0.3.1`, `v0.3.0`, `v0.2.2`, `v0.2.1`, `v0.2.0`) are published on GitHub Releases.
Publishing a release:

1. Bump `version` in `Cargo.toml` and `Cargo.lock`, update the changelog and
   release docs, and commit.
2. Push `main` and wait for the `main` CI run for that exact commit to pass and
   upload its `windows-release-assets` artifact.
3. Push a tag matching the crate version, e.g.
   `git tag v0.5.1 && git push origin v0.5.1`.

`.github/workflows/release.yml` verifies the tag matches `Cargo.toml`, checks
the legal/asset release gates, downloads the verified same-commit `main` CI
artifact, computes SHA-256 and sizes, writes `manifest.json`, signs it into
`manifest.sig` with the `UPDATE_SIGNING_KEY` secret, stages the required legal
notices, and publishes immutable assets to the GitHub Release. The workflow
fails closed when the signing secret or verified CI artifact is missing. The
app downloads from `releases/latest/download/manifest.json`, so no GitHub API
token or rate-limited API call is needed. Full details and the pre-tag
checklist are in [`docs/RELEASING.md`](docs/RELEASING.md).

## Catalog, maps, and assets

- `src/catalog.rs` holds the runtime catalog overlay and synthetic
  `#[cfg(test)]` fixtures used only by unit tests; production builds ship no
  bundled businesses, products, or catalog photos. The legacy snapshot assets
  and `gen_catalog.py` generator were removed; live data comes from LUMON Core
  and its local disk cache (`src/catalog_cache.rs`).
- Map surfaces use live Esri/OpenStreetMap raster tiles with a disk cache and a
  bundled `assets/photos/map-limon.webp` offline/headless fallback. Required
  attribution is shown for the active layer. `assets/photos/map-limon.webp` is
  OpenStreetMap-derived and remains subject to OpenStreetMap attribution and
  ODbL terms.

### Assets and provenance

- **Project brand:** the B3 Beacon mark, `src/icons.rs` `BEACON`, and the app
  icons/favicons/platform layers in `assets/icons/*` are original LUMON
  Desktop brand assets. No registered-trademark claim is made; see
  [`ASSETS.md`](ASSETS.md) and [`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).
- **Hero and catalog media:** the home hero now uses the live catalog product
  photo. The legacy bundled hero photo, catalog photo sets, `assets/media/*`
  captures, and catalog generator were removed from the current tree; copies in
  git history are not re-imported without documented provenance.
- **Map:** `assets/photos/map-limon.webp` is OpenStreetMap-derived and remains
  subject to OpenStreetMap attribution and ODbL terms.
- **Runtime media:** catalog/business images are fetched from the LUMON API and
  cached locally; rights belong to their uploaders/operator.

See [`ASSETS.md`](ASSETS.md), [`assets/README.md`](assets/README.md), and
[`docs/BRAND_AND_ASSETS.md`](docs/BRAND_AND_ASSETS.md).

## Layout

### Shell and design system

| Path | Responsibility |
|---|---|
| `src/main.rs` | Entry point, `State`, lifecycle, startup/poll wiring, app icon |
| `src/view.rs` | Borderless titlebar, sidebar, floating panels, modals, toasts |
| `src/ui.rs` | Quiet UI primitives, disclosures, focus helpers |
| `src/marketplace_ui.rs` | Shared product/business cards |
| `src/theme.rs` | Theme styles, appearance, tokens, type scale |
| `src/icons.rs` | Lucide-geometry stroke icons and project mark |
| `src/transition.rs` | Update lens transition + update prompt/notice |
| `src/onboarding.rs` | First-run welcome overlay |
| `src/notifications.rs` | Titlebar bell + notices panel |
| `src/toasts.rs` | Toast queue and view |
| `src/settings.rs` | Ajustes: theme, appearance, map, updates, security, session |
| `src/persistence.rs` | Local preferences encode/load/autosave |

### Cliente marketplace, checkout and maps

| Path | Responsibility |
|---|---|
| `src/map_home.rs` | Cliente Inicio map home: full-bleed business map, markers, floating card (businesses/products), Mapa/Catálogo toggle |
| `src/home.rs` | Cliente catalog feed, categories, products, businesses, favoritos |
| `src/explore.rs` | Explorar: filter column, active chips, incremental load-more |
| `src/index.rs` | Shared catalog indexes, accent-folded search, geo distances |
| `src/storefront.rs` | Business storefronts: banner, search, categories, products |
| `src/deals.rs` | "Para ti" picks, "Vistos recientemente", "Vuelve a pedir" |
| `src/shop.rs` | Product window, cart, checkout, fees, orders, confirmation |
| `src/tracking.rs` | Order tracking modal |
| `src/chat.rs` | Temporary customer↔courier chat panel |
| `src/location.rs` | User location modal, clean location gate (input -> full map), OSM map panel, distances, geocoding hooks |
| `src/map_tiles.rs` | Basemap layers, attributions, tile projection, fallback |
| `src/map_cache.rs` | Persistent on-disk map tile cache |
| `src/photos.rs` | ImageCache loading for bundled, map and remote media |

### Catalog, identity and API

| Path | Responsibility |
|---|---|
| `src/catalog.rs` | Runtime catalog overlay + synthetic test fixtures |
| `src/catalog_cache.rs` | On-disk API catalog and media cache |
| `src/cloud.rs` | LUMON API client, auth, OAuth/passkey handoffs, catalog/orders/merchant, geocoding, tiles, device location |
| `src/auth.rs` | Auth overlay, local fallback accounts, session apply/sign-out |
| `src/auth_validate.rs` | Registration validation (cédula, email, password rules) |

### Negocio, Fleet Node and updates

| Path | Responsibility |
|---|---|
| `src/roles.rs` | Negocio (Panel/Pedidos/Productos/Clientes) + Courier deliveries |
| `src/merchant.rs` | Owned business setup, local catalog CRUD, runtime catalog sync |
| `src/merchant_ui.rs` | Shared operations primitives (Negocio + Fleet console) |
| `src/agency.rs` | Owner-scoped Fleet dashboard: map/detail, roster |
| `src/agency_ops.rs` | Fleet console: invites/QR/detail, incidents/consult, reports, admin, retention, diagnostics, audit |
| `src/fleet_node/` | Fleet Node bridge: config, model, REST/WS client, actions, managed sidecar |
| `src/updater/` | Signed GitHub Releases updater: manifest, verify, install, worker |

### Repository

| Path | Responsibility |
|---|---|
| `fleet/` | Fleet crates in the root Cargo workspace: `fleet-protocol`, `fleet-node`, `fleet-transport`, `fleet-cli` |
| `docs/` | Public technical documentation |
| `docs/screenshots/` | Live desktop app screenshots used by this README |
| `assets/` | Project icons and bundled map/fallback media (see [`ASSETS.md`](ASSETS.md)) |
| `scripts/` | Perf script and release manifest signer |
| `DESIGN.md` | Canonical design direction |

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
[`ACKNOWLEDGEMENTS.md`](ACKNOWLEDGEMENTS.md). Project brand and runtime media
notes are in [`ASSETS.md`](ASSETS.md) and [`docs/LICENSING.md`](docs/LICENSING.md).
