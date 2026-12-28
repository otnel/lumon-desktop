# Lumon Desktop Roadmap

Lumon Desktop is a **source-available** native Rust desktop app for LUMON, a
neighborhood marketplace. The supported target is Windows x64. It is **not
OSI-approved open-source software**: the project's original code and
documentation are governed by the MIT License in [`LICENSE`](LICENSE) together
with the usage restriction in [`NOTICE.md`](NOTICE.md). Third-party components
remain under their own licenses ([`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)).

This roadmap records what ships today and the next milestones. Dates are not
promised; scope is. Current version: **`0.2.2`** in `Cargo.toml`. Official
releases are published on GitHub Releases; see [`docs/RELEASING.md`](docs/RELEASING.md).

## Vision

A single desktop app that is equally **commercial and operational**: customers
buy from neighborhood businesses, owners run their catalog and orders, and
couriers work a live fleet from an agency console.

- **Fast and native:** Rust + Rune, GPU-rendered, no webview, no JavaScript,
  no `unsafe`, 60 Hz SNAPPY micro-interactions with fast press feedback.
- **Calm and legible:** Quiet Interface discipline, **Monocromo** as the
  default theme plus **Ultramar** (Color), **Esmeralda**, **Atardecer**, and
  **Violeta**, tonal depth, zero drop shadows, Spanish-first copy.
- **Honest:** real catalog, node, and session data only; explicit loading,
  empty, stale, error, and disabled states; never fabricated metrics,
  discounts, couriers, positions, or testimonials.
- **Trustworthy:** no secrets or card data in the client; signed updates that
  fail closed; sensitive actions confirmed and attributed; short-lived fleet
  credentials verified with DPoP.
- **Source-available:** distributed under `LICENSE` + `NOTICE.md`, with
  unverified assets excluded from public credits and redistribution until
  provenance and trademark status are confirmed.

## Current state (v0.2.0)

Shipped in the current 0.2.0 codebase and covered by the headless test suite
and snapshots. A full change history lives in [`CHANGELOG.md`](CHANGELOG.md).

### Platform and shell

- Windows x64 build with Rust `1.99.1` (edition 2024), Rune `0.3` pinned at
  `705c95710c6ed650dcb5888081542f3efbd27a1e`, MSVC toolchain, and embedded app
  icon; `#![forbid(unsafe_code)]`.
- Borderless titlebar, collapsible sidebar, floating panels that split when the
  temporary customer↔courier chat is open, centered overlays, command palette
  (`Ctrl/Cmd+K`), toasts, notifications bell, and first-run onboarding.
- Quiet Interface primitives (`src/ui.rs`, `src/marketplace_ui.rs`,
  `src/merchant_ui.rs`), five themes × Sistema/Claro/Oscuro appearance,
  persisted theme/motion/map preferences, and Reduce Motion support.

### Profiles

- **Cliente:** Inicio, Explorar, Pedidos, Favoritos, Ajustes.
- **Negocio:** Panel, Pedidos, Productos, Promociones, Clientes, Horario,
  Ubicaciones, Equipo, Analíticas, Ajustes.
- **Courier admin:** Panel, Couriers, Entregas, Invitaciones, Incidentes,
  Reportes, Administración, Ajustes.
- Profiles never mix; each has its own navigation, home, data, and guards.

### Cliente marketplace and commerce

- Compact discovery home with hero, global search, recent searches, categories
  derived from the catalog, "Para ti" picks, "Vuelve a pedir", "Vistos
  recientemente", distance-sorted businesses, bounded product grid, favorites,
  and quick-add.
- Explorar workspace with collapsible filters (hierarchical categories,
  searchable business selector, price/distance bands, five sort options),
  removable active-filter chips, honest counts, and incremental "Cargar más".
- Dedicated business storefronts, product window with real option groups and
  deltas, shared `OnceLock` catalog/search/geo index.
- Production builds load the live LUMON API catalog (businesses, products,
  option groups, and images), cache it on disk for 12 hours and reuse cached
  media; unit tests use synthetic fixtures, not bundled production data.
- Cart → pickup or express delivery → payment → review → confirmation.
  Signed-in checkout syncs the cart to the LUMON API, reads the server quote
  and payment methods, uploads a user-selected SINPE receipt image, and places
  the order server-side. Local/offline checkout charges a flat **₡1.500**
  delivery fee and a fixed **₡150** platform service fee per order; totals are
  shown consistently in review, confirmation, and tracking. SINPE Móvil and
  cash are selectable; card stays visible but disabled as "Próximamente".
- Pedidos with status timeline, reorder, tracking modal, temporary
  customer↔courier chat with quick replies and collapse, and in-app
  notifications.

### Location and maps

- User-entered location (label + lat/lng) with Nominatim geocoding (country
  code CR) and Windows Geolocator permission flow; no hardcoded zone presets;
  haversine distances; honest "Sin ubicación" / "Elegir ubicación" states.
- Four tile-backed basemap layers: Esri **Mínimo** (default), Esri **Oscuro**,
  Esri **Calles**, and OpenStreetMap **Standard**, each with visible
  attribution.
- Persisted map settings: layer, auto-fit detail (Amplia/Barrio/Cercana),
  follow mode, and refresh interval (5 s / 8 s / 20 s / manual; default 8 s).
- Disk tile cache under `%APPDATA%\lumon-desktop\map-cache\`, center-out
  parallel tile fetch, cached parent/child fallback while tiles load, and a
  bundled Limón fallback raster for offline/headless builds.

### Negocio operations console

- Signed-in Negocio accounts create and own their business and save cloud
  business locations through `business.update`; interactive address/map
  picker with pan, zoom, and click-to-place.
- Cloud-loaded data for the signed-in account: business identity/settings,
  hours (`business.settings`), catalog (`products.list`), merchant categories
  (`products.merchantCategories`), promotions (`promotions.list`), staff
  (`business.staff`), order queue (`orders.queue`), reviews
  (`reviews.listForBusiness`), and order totals/analytics.
- Local catalog CRUD, categories, promotions, weekly hours, team roles,
  locations, pause/resume, order stages, and runtime catalog sync so Cliente
  can buy local products; sold-out products hidden from the public catalog.
- Honest empty/loading/error states everywhere; no invented metrics or reviews.

### Accounts and settings

- LUMON API authentication (default `https://api.pymeshub.lat`, override
  `LUMON_API_URL`): email/password sign-in, full registration validation
  (names, email, 12+ character password + confirmation with reveal, Costa
  Rican cédula, role, age, terms, privacy), 6-digit email verification/resend,
  bearer session storage, sign-out, and `users.me` role resolution.
- Google (`pymeshub://auth/google`), Apple, and Passkey browser handoffs
  returning through `pymeshub://auth/desktop` with one-time attempt-bound
  ticket exchange; `pymeshub` URL scheme registration.
- Ajustes: theme/appearance/motion, map card (including user location),
  Updates card, Security card (**Passkeys y seguridad**), profile/sign-out,
  reset filters/clear cart plus explicit confirmation dialogs for resetting
  preferences and clearing session data, shortcuts, and data attribution.
- Deterministic local auth fallback (`accounts.txt`, `session.txt`,
  `email-outbox.txt`, PBKDF2-HMAC-SHA-256) for headless snapshots, scripts,
  and tests.
- Local persistence of preferences, location, map settings, local merchant
  records, and local Fleet console records; session data stays in memory.

### Courier admin, Fleet Node, and LUMON Core boundary

- **Managed local Fleet Node:** one-click activation fetches issuer metadata
  from the LUMON API (`GET /fleet/v1/issuer`), registers the node when a
  signed-in bearer is available, generates local admin/tenant/port/DB config,
  spawns the bundled `fleet-node.exe` sidecar, waits for `/healthz`, persists
  `fleet-node.json`, and auto-starts on later launches. Managed default
  transport is **OpenTunnel**; env overrides (`LUMON_FLEET_NODE_URL` +
  `LUMON_FLEET_ADMIN_TOKEN`) remain developer/remote only.
- **Honest no-service states:** without a node, Courier admin shows "Sin
  servicio" / "Solo datos locales" and invents no couriers, positions, or
  metrics.
- **Panel:** side-by-side live map and selected-courier detail, KPI tiles from
  node metrics, courier picker, and rolling **10-minute GPS trail**. Stale or
  disconnected positions (>120 s) are marked "Sin señal" with timestamps and
  never rendered as current.
- **Couriers / Entregas:** node roster with shared profile summary and device
  sessions; session express deliveries with tracking access.
- **Invitaciones:** node-only one-time QR/code invites (256-bit token, default
  600 s TTL), in-memory token/QR card, detail sheet, revoke/delete with
  confirmation; tokens/QR never persisted or logged.
- **Incidentes:** node create and triage with strict transitions, read-only
  consult sheet (timeline, description, attached location), and Rust
  `can(role, action)` guards.
- **Reportes:** CSV to clipboard (fleet, incidents, audit) with formula-
  injection mitigation, no disk write and no GPS trail columns; LUMON
  order/delivery KPIs (30 days) fetched from Core and attributed to active
  Fleet shifts, shown as unavailable when Core is unreachable.
- **Administración:** simplified disclosures, real node status, connection
  check, toggle-switched manual retention scopes with immediate scoped purge,
  session-only role preview (not multi-user auth), diagnostics, and a
  virtualized audit log.
- **Profiles:** agency identity/place published through
  `PUT /fleet/v1/admin/profile` and exposed in `GET /fleet/v1/capabilities`;
  couriers share or withdraw contact, vehicle, service area, and metrics via
  `PUT /fleet/v1/me/profile`.
- **Core reporting:** durable SQLite outbox relay to `POST /fleet/v1/ingest`
  (membership/shift summaries, incidents with explicit report coordinates,
  audit, aggregated metrics every 60 s) plus public origin publication to
  `POST /fleet/v1/nodes/origin`. Raw GPS samples and the 10-minute trail never
  leave the node.
- **Fleet crates (root workspace):** `fleet-protocol` (shared with the desktop by path),
  `fleet-node`, `fleet-transport` (direct + pinned OpenTunnel `=0.6.2`), and
  `fleet-cli`; SQLite WAL with serialized writes and schema migrations;
  opt-in SQLCipher database encryption (env key for self-hosted, one-click
  Credential Manager key on the managed desktop) plus WAL-safe backups;
  ES256 JWS + RFC 9449 DPoP verification with persisted replay protection;
  one-time invites; retention; live WebSocket snapshots/deltas/heartbeats.

### Signed updates and release tooling

- Signed GitHub Releases updater: Ed25519 manifest signature verified with an
  embedded public key (`ring`), semver gating, HTTPS enforcement, SHA-256 +
  exact-size checks while streaming and before activation, staging under
  `%LOCALAPPDATA%\Lumon`, versioned installs with root launcher, detached
  relaunch helper, startup confirmation, automatic rollback on pre-confirm
  failure, and 6-hour auto-check.
- Update prompt with one-shot lens transition; **Ajustes → Actualizaciones**
  status/progress/check/restart controls; config, SQLite databases, and
  sessions stay outside the versioned install root.
- Release workflow `.github/workflows/release.yml` builds desktop + Fleet Node,
  checks tag/version match, signs the manifest, and attaches legal documents;
  CI workflow runs gitleaks, documentation checks, and locked tests for the desktop and Fleet crates.
- Headless snapshot scenes, scripted perf check (`over budget 0`), catalog
  generator, and manifest signer scripts.

### Known limitations in 0.2.0

- Orders and checkout are session-local in the desktop; merchant cloud order
  queues are read-only, and only business location updates are written back
  to the API.
- Multi-business carts are not yet grouped into per-business orders and
  delivery quotes.
- SINPE Móvil proof upload and hosted card payments are not implemented; card
  stays disabled.
- Chat, notifications, and order status events are local to the session, not
  server-transported.
- Fleet admin authentication is a single configured Bearer token; the desktop
  role preview is a UI preview, not multi-user RBAC. Core revocation-feed
  polling and per-device rate limiting are not implemented.
- Unverified project assets are still bundled in the repository but excluded
  from public credits and redistribution until provenance/trademark clearance.
- Only Windows x64 is supported and released; there is no installer (raw
  executables + signed manifest).

## Next (v0.3)

| Feature | Why it matters | Acceptance criteria |
|---|---|---|
| **1. Public-release readiness** — clear or replace excluded assets, confirm map/geocoding provider terms, publish the first signed release. | The source tree and release artifacts must not redistribute unverified photos, media, or brand marks, and the public legal set/CI checks must be complete. | • Every excluded asset is cleared with recorded provenance/trademark evidence or replaced; `ASSETS.md`, `docs/BRAND_AND_ASSETS.md`, `ACKNOWLEDGEMENTS.md`, and `THIRD_PARTY_NOTICES.md` stay in sync.<br>• OpenStreetMap/Esri/Nominatim terms and tile caching are verified for the release.<br>• The first signed public release tag passes CI and publishes desktop + `fleet-node.exe` + manifest/signature + legal documents; the updater path from the previous release and rollback are exercised. |
| **2. Merchant catalog writes** — write Negocio products, categories, promotions, hours, team, and order stages through the LUMON API; live catalog loading, server-side checkout, and SINPE proof upload are shipped. | Merchant writes still live in local state or read-only cloud reads, so changes do not reach other devices yet. | • Negocio CRUD for products, categories, promotions, hours, team, and order stages writes through the API with field-level Spanish validation and optimistic-error recovery.<br>• A changed product or promotion appears to Cliente on another device after reload.<br>• Network failure preserves the form and never shows a false success. |
| **3. Multi-business cart rules** — group items by business with per-business subtotal, delivery fee, minimum, and split-order behavior. | Mixed-business carts are common; unclear rules produce wrong totals and merchant disputes. | • The cart shows one group per business; display totals equal the sum of groups.<br>• Checkout blocks conflicting fulfilment, unmet minimums, or out-of-range delivery with a specific Spanish reason; the API enforces the same rules.<br>• One checkout produces one order ID per business linked by a shared group reference. |
| **4. SINPE receipt tracking** — receipt upload is shipped (PNG/JPG/WebP, 5 MB cap, inline errors); add preview/replace and merchant confirmation state. | SINPE Móvil is the primary local payment method; confirmation state reduces disputes and manual follow-up. | • The Cliente can preview or replace the attached receipt before submit.<br>• The order stays payment-pending until Negocio confirms receipt with timestamp and actor.<br>• Receipts are access-controlled and never written to logs or local disk outside the OS-protected cache. |
| **5. Hosted card payments** — enable the card option through a hosted provider flow; card data never enters the app. | Completes the three payment choices already visible and serves customers without SINPE or cash. | • Card is selectable only when the server advertises provider availability; otherwise it stays visibly disabled with no dead click.<br>• The app never receives or stores PAN/CVV; orders are marked paid only after server-verified status.<br>• Declined/cancelled payment returns to review with cart, address, and total intact. |
| **6. Order-scoped chat and status events** — move temporary chat and the status timeline to server-backed order events with timestamps, actor, and ordering. | Users need delivery coordination and reliable status updates across devices instead of session-only state. | • Messages and order events are ordered by server timestamp; failed sends show retry and never appear delivered.<br>• Duplicate/out-of-order events never move status backward; invalid transitions are rejected; stale/offline states are explicit.<br>• Chat is readable only by the two participants of an active order and is read-only after closure. |
| **7. Native notifications** — OS notifications for order status, incoming chat, and delivery assignment with per-category settings. | Operators working outside the app miss time-critical updates. | • Clicking a notification opens the related order/conversation; dismissing leaves the event in history.<br>• Toggles persist and disabled categories emit no OS notification.<br>• Denied OS permission shows an honest state and keeps events visible in Pedidos. |
| **8. Accessibility audit** — keyboard, focus, labels, contrast, reduced motion, and text scaling across all profiles and themes. | Desktop power users rely on keyboard flow and public software must be usable by everyone. | • Every control is reachable in logical tab order with a visible focus ring in all five themes × appearances.<br>• Modals trap focus and close on Escape; focus returns to the trigger; outside-click rules stay intact.<br>• Text and UI contrast meet WCAG 2.1 AA; Reduce Motion holds loops and one-shots; zero open P1/P2 findings. |
| **9. Fleet hardening** — Core revocation-feed polling, per-device rate limiting, and documented multi-admin path. | The node currently revokes locally in real time and uses one admin bearer token; operators need stronger operational controls. | • A revoked courier is blocked on the next credential/session exchange after Core revocation propagation, with a clear audit trail.<br>• Per-device request rate limits apply beyond batch caps and bounded live channels.<br>• Admin auth remains header-only, constant-time, and never puts tokens in URLs; any multi-admin design is additive and opt-in. |

## Later (v1.0)

| Feature | Why it matters | Acceptance criteria |
|---|---|---|
| **1. Packaging and signing** — reproducible Windows installer, code-signed binaries, SHA-256 checksums, and an SBOM. | Trustworthy downloads reduce OS warnings and let anyone verify what they run. | • CI builds release artifacts from a tagged commit and publishes matching checksums and an SBOM.<br>• The Windows package is code-signed; verification steps are documented.<br>• A clean Windows machine installs and launches to sign-in or onboarding with no missing runtime dependency, and updates preserve user data. |
| **2. Offline cache and sync replay** — account-scoped cache of catalog, businesses, addresses, and active orders with idempotent write replay. | Flaky local connections should not blank the marketplace or create duplicate orders. | • Last synced catalog/orders open without network with a last-update label; writes are disabled or explicitly queued.<br>• Reconnect replay is idempotent (at most one order per submission).<br>• Cache is cleared on sign-out, bounded by a documented cap, and stored in an OS-protected location. |
| **3. Multi-language** — externalized strings with Spanish (default, Costa Rica) and English, system-locale detection, and an in-app selector. | Opens the app to English-speaking users and contributors without forking the interface. | • No user-facing literals remain in UI code; switching language applies without restart and missing keys fall back to Spanish.<br>• CRC prices, dates, and numbers follow locale conventions.<br>• Both locales pass snapshot and truncation checks for cards, buttons, and modals. |
| **4. Performance budgets in CI** — documented frame-time, startup, and memory budgets enforced on reference hardware. | The 60 Hz feel is a product promise and regresses easily as features land. | • Perf checks report `over budget 0` for home, grid scroll, product window, cart, checkout, tracking, and Fleet map on reference hardware.<br>• Release cold start to interactive is ≤ 2 s; sustained grid scroll keeps p95 frame time ≤ 16.7 ms; memory stays within a published cap.<br>• CI blocks a release when a budget regresses and publishes current numbers. |
| **5. Scale path for catalog** — full row virtualization, server cursor pagination, and an indexed search service. | The local cache is bounded; real catalogs reach thousands of businesses and tens of thousands of products. | • Grids virtualize rows with stable keys instead of bounded slices.<br>• Search/facets/geo ranking move behind a versioned endpoint with cursor + limit + total counts.<br>• Folded search, counts, and empty states remain identical in behavior and honest under API errors. |
| **6. Fleet administration maturity** — optional multi-admin RBAC, retention/audit review tooling, and deployment observability. | Larger agencies need shared administration and verifiable operational history beyond one bearer token. | • Admin roles/actions are enforced server-side with audit attribution; existing single-token mode remains supported.<br>• Retention runs, report replication, and WebSocket health are observable without exposing secrets or GPS.<br>• Backup/restore and key-rotation runbooks are documented and tested. |
| **7. Optional rendering exploration** — evaluate archived Rune effects/glass/shaders research only where it respects Quiet Interface, contrast, Reduce Motion, and the frame budget. | The pinned Rune runtime offers gradients, materials, and effect slots, but decorative complexity must not compromise legibility or 60 Hz. | • Any adopted effect has a static fallback, is inert where decorative, and holds zero-frame rest behavior.<br>• Text contrast and layout stay identical across all themes and appearances; Reduce Motion holds loops at a calm pose.<br>• `over budget 0` and snapshot verification remain mandatory for every change. |

## Non-goals

- No webview, embedded browser shell, JavaScript runtime, or move away from
  Rust + Rune on the desktop.
- No fabricated metrics, reviews, testimonials, discounts, couriers,
  positions, or availability; all data traces to the API, an authenticated
  Fleet Node, cached/API catalog data, or explicit session state.
- No manual courier creation, sample fleet, or synthetic positioning in
  product builds.
- No card data handling, in-house payment processing, or cryptocurrency
  payments.
- No multi-country tax, currency, or logistics engine in v1.0; Costa Rica and
  CRC remain the initial marketplace scope, with user-entered locations and
  real coordinates rather than hardcoded zones.
- No native mobile apps, public marketing site, or merchant web dashboard in
  this repository; LUMON Core, the LUMON API backend, and the mobile/web apps are
  external boundaries.
- No autonomous agents that place orders, send messages, or change catalog or
  pricing without explicit user confirmation.
- No silent updates, silent telemetry, background collection of contact or
  location data, or reliance on Fleet views for emergency response.
- No multi-user RBAC claim for the desktop `role_view` preview.
- No claim that the project is open-source or OSI-licensed; no rights are
  claimed for excluded, unverified assets, and no trademark clearance is
  implied.

## Design and engineering contract

The visual and interaction contract is [`DESIGN.md`](DESIGN.md), with mandatory
skills in `.claude/skills/lumon-desktop-design/SKILL.md` and
`.claude/skills/lumon-desktop-engineering/SKILL.md` (mirrored under
`.agents/skills/`). Engineering rules and verification gates live in
[`AGENTS.md`](AGENTS.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md). Architecture
and trust boundaries are in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md);
archive research notes that are **not** shipped features live under
[`docs/archive/`](docs/archive/).
