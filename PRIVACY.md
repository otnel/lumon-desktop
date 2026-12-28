# Privacy Notice for Lumon Desktop

**Last updated:** 2026-12-25

This notice describes how Lumon Desktop handles information. It is written to
be **operator-neutral**: a build of the app can be configured to use a
configurable external account and marketplace backend (the **Backend**), and
the optional Fleet Node can be self-hosted or operated by a third party.

The repository maintainers make the source code and official release artifacts
available. They do not operate every Backend or Fleet deployment that a
distributor, organization, or user may choose. The operator of the Backend or
Fleet deployment is the **controller** for the data that deployment processes
and must publish its own identity, contact details, and any deployment-specific
notice.

## Deployment operator notice

Before offering the app, the distributor or Backend operator must publish its
own notice stating its legal name, registered address or region, privacy
contact, Backend endpoints and hosting regions, any data protection officer or
representative, its privacy notice URL if different, and the effective date of
that notice. If no operator notice is available for your build, ask the
distributor or Backend operator who controls the service before using it.

## Scope and roles

This notice covers:

- The desktop application and its local storage on your device
- The optional self-hosted Fleet Node workspace under `fleet/`
- The desktop app's network flows to a configured Backend, map and geocoding
  providers, update service, and optional tunnel relay

It does not cover a Backend's own website, mobile app, merchant systems, or
third-party services, which are governed by their operators' notices.

Roles:

- **Local data:** stored on your device under your control. The project
  maintainers do not receive it.
- **Backend operator:** controller for account, authentication, marketplace,
  merchant, saved-address, order, review, and Fleet report data processed by the
  Backend. The operator determines server-side retention, access, and deletion.
- **Self-hosted Fleet Node operator:** the person or organization deploying the
  Fleet Node is the controller for its database, admin access, courier data,
  and any reports it sends to a Backend.
- **Repository maintainers:** maintain the source and official GitHub release
  artifacts. GitHub processes download request metadata under GitHub's own
  policies.

## Information the app processes

### Account and authentication

When you use online authentication, the app sends the following to the
configured Backend:

- Registration details: first, middle, and last name parts, email address,
  password, national identification number (cédula), selected account role,
  confirmation that you are 18 or older, and acceptance of terms and privacy
  notices.
- Sign-in details: email and password, or the provider handoff requested
  through Google, Apple, or passkey.
- Email verification: a six-digit code delivered through the Backend's email
  flow.
- Session information: a bearer session token, email, display name, role, and
  authentication provider availability/capability flags.

The Backend handles password verification and verification-email delivery. The
desktop app does not embed a mail service. Passwords and session tokens are
sent over the configured Backend transport; production deployments should use
HTTPS.

Google sign-in opens in the system browser and returns through a registered
custom-scheme deep link. Apple and passkey sign-in use a browser handoff and
return through a registered deep link. The browser returns a short-lived
one-time ticket that the app exchanges with the Backend for a session; the
ticket is not accepted as a session token directly. Google, Apple, and passkey
providers process authentication data under their own notices.

In local/headless fallback mode—used for headless snapshots, scripts, tests,
and local-only development—the app stores a local account record with a salted
PBKDF2-HMAC-SHA-256 password digest, a verification-code digest, and a local
verification-email preview. Raw passwords are not written. Interactive product
builds use the configured Backend.

### Marketplace, merchant, and order data

Depending on your role and the features you use, the app processes:

- **Cliente:** email, name, role, saved addresses from the Backend, chosen
  location label and coordinates, favorites, cart, orders, pickup/delivery
  details, and temporary customer↔courier chat messages. The app may read a
  saved Backend address to use as your location when you have not chosen a
  local location.
- **Negocio:** business name, category, address and coordinates, logo/cover and
  product images, catalog products, categories, prices, stock, promotions,
  weekly hours, team names and roles, order queue and statuses, reviews (author
  name, rating, comment), and analytics totals. A business location update is
  sent to the Backend for a Backend-managed business.
- **Orders and payments:** order references, status, item summary, totals,
  fulfilment and payment method labels, and delivery details. For SINPE Móvil
  orders you may attach a receipt image (PNG, JPG, or WebP, up to 5 MB) that
  you explicitly select through the file picker; the app reads that image and
  sends it to the Backend for the order. The app keeps the card option disabled;
  it does not process card payments or hold funds. Backend and merchant
  operators handle order, delivery, and payment records.

Cart, checkout drafts, orders, chat messages, and some tracking data are
primarily session-local in current builds. Favorites, your chosen location,
local merchant records, and other preferences are saved locally as described
below. Local business, product, promotion, team, hours, and order-stage records
may persist locally so they can be synced into the runtime catalog.

### Location, geocoding, and maps

- You can type an address or place. The app sends that query to OpenStreetMap
  Nominatim, with a country filter for Costa Rica and a generic app User-Agent,
  to obtain coordinates and a display label. Nominatim receives the query text
  and your IP address.
- You can request device location. On Windows, the app uses the OS geolocation
  permission prompt and Geolocator. The operating system shows the permission
  prompt; the resulting coordinates fill the location form. The app does not
  send device location to the repository maintainers.
- Your chosen location label and coordinates are stored locally in `prefs.txt`
  (and may also be entered into a Backend business or address form if you save
  one).
- Map views fetch raster tiles from third-party map providers. The app uses
  OpenStreetMap Foundation tiles for the standard layer and Esri ArcGIS Online
  tiles for other layers (with attribution to the data providers shown on the
  map). Tile requests reveal your IP address, requested tile coordinates, and
  approximate viewed area to those providers. Public map imagery is cached
  locally under `map-cache` so recent areas can render offline. Live catalog
  responses and selected remote images are similarly cached under
  `catalog-cache` (catalog JSON with a 12-hour TTL; media by URL hash) so
  launches do not re-download the marketplace each time.
- Courier locations shown in the Fleet console are courier data supplied by the
  Fleet Node, not map-provider data. See "Fleet operations" below.

### Fleet operations and courier data

Fleet features run only when a Courier admin activates the managed local node
or connects to a configured Fleet Node.

- **Managed node setup:** the app generates a local admin token, agency and node
  IDs, a loopback port, and a SQLite path; fetches issuer metadata and a public
  key set from the Backend; registers the node with the Backend when signed in
  to obtain a report-ingest token; and starts the `fleet-node` sidecar. The
  node's admin token, IDs, endpoint metadata, paths, transport settings, and
  optional report-ingest token are stored in `fleet-node.json`.
- **Courier onboarding:** a courier joins by redeeming a one-time invite QR or
  code from an authenticated mobile app session. The clear-text invite token,
  join URL, and QR payload are generated by the Fleet Node and kept in the
  desktop app's memory only. Invite metadata (not the clear-text token) may
  remain in local console records. The Fleet Node stores only a hash of the
  invite token.
- **Courier operations:** the Fleet Node processes member and device
  identifiers, pairwise courier identifiers, shifts, session/device bindings,
  latest location, a rolling ten-minute GPS trail for the agency map, incident
  reports (description, category, severity, status, optional explicit location
  and resolution notes), audit events, and aggregated operational metrics.
  If a courier explicitly opts in to sharing their profile with the agency's
  desktop console, the node also stores the shared display name, cédula
  (national ID number from the courier's own account), email, phone, vehicle
  and plate, service area, and delivery metrics; withdrawing sharing deletes
  that shared profile. Stale or disconnected GPS is marked "Sin señal" rather
  than shown as current.
- **Local storage:** a managed node stores its operational data in
  `fleet-node.sqlite3` (with SQLite WAL/SHM files) in the user configuration
  directory. The node keeps only the last ten minutes of GPS samples and purges
  them automatically; ending a shift or revoking a courier deletes the latest
  position and trail. Incident descriptions and coordinates are not placed in
  audit rows; audit reasons are operator-provided or short field-change
  summaries.
- **Report replication:** when configured, the Fleet Node sends structured
  reports to the Backend: membership, shift summaries, incidents (description
  and explicit report coordinates), audit, and aggregated metrics. **Raw GPS
  samples and the rolling ten-minute trail never leave the node.** The
  Backend's default report retention is 90 days and is configurable from 7 to
  365 days. An administrator can manually delete selected retained datasets on
  the node.
- **Transport:** the managed node defaults to OpenTunnel, a blind TLS tunnel to
  its loopback listener. TLS terminates in the Node; the relay sees connection
  metadata (such as IP addresses, timing, and volume) but not plaintext or the
  Node TLS key. OpenTunnel identity/state is kept under the app's
  `opentunnel-data` directory. A direct deployment expects a TLS reverse proxy.
- **Local console records:** in local/legacy console mode, invite metadata,
  incidents, audit entries, retention settings, and diagnostics timestamps may
  be stored in `prefs.txt`.

### Updates and diagnostics

On Windows x64, the app checks for updates by requesting the release manifest
and signature from GitHub Releases over HTTPS and, when a newer verified version
is available, downloading the desktop and Fleet Node executables. GitHub
receives request metadata such as your IP address and User-Agent; the update
request does not require a GitHub account or a GitHub API token. Update state
and launcher/helper diagnostics are stored locally under `%LOCALAPPDATA%\Lumon`
(or the configured development install root). Secrets and downloaded staging
paths are not persisted in update state.

The desktop code in this repository does not embed advertising or third-party
analytics SDKs. It does not read contacts or arbitrary user files; it only
reads a SINPE receipt image that you explicitly select in the checkout file
picker. It does not process card payments. If a deployment adds its own
telemetry or integration, that deployment's operator must disclose it.

## Local files and storage

On Windows, app configuration lives under `%APPDATA%\lumon-desktop` (falling
back to XDG or home config directories on other platforms). Updates live under
`%LOCALAPPDATA%\Lumon`. Map cache may live under the config directory on
Windows or an XDG/home cache directory elsewhere.

| File / directory | What it may contain | Notes |
|---|---|---|
| `prefs.txt` | Theme, appearance, motion, map layer/detail/auto-fit/sync, chosen location label and coordinates, sort, favorites, onboarding/auto-update flags, local merchant business/catalog/promotions/hours/team/order-stage records, agency name/owner, local Fleet console records, retention settings, diagnostics timestamp | Plain `key=value` text; some fields are hex-encoded, **not encrypted**. May contain personal and business data. |
| `accounts.txt` | Email, role, verification flag, salted PBKDF2 password digest, verification-code digest | Local/headless fallback only; no raw password. |
| `email-outbox.txt` | Local verification-email preview with email and code | Local/headless fallback only. |
| `session.txt` | Signed-in email and role (or email in local fallback) | Removed on sign-out. |
| `cloud-token.txt` | Legacy plain-text Backend bearer token | Migrated once to Windows Credential Manager and deleted; only used on non-Windows config fallback. |
| `fleet-node.json` | Managed node admin token, agency/node IDs, issuer/JWKS URLs, loopback address, SQLite path, transport settings, optional report-ingest token | Sensitive credential file; 0600 permissions are set on Unix; Windows relies on user-profile access controls. Never contains the database encryption key. |
| Windows Credential Manager (`lat.pymeshub.desktop` / `fleet-db-key`) | Optional Fleet Node database encryption key for the managed node | Stored only after the admin enables **Administración → Protección de datos**; encrypted by Windows for the signed-in user. Outside Windows the key is a 0600 key file. |
| `fleet-node.sqlite3` (+ WAL/SHM) | Fleet Node operational data: members/devices, hashed invites and sessions, shifts, latest positions, ten-minute trail, incidents, audit, metrics, replay/idempotency state, and the outbound report queue | Opt-in SQLCipher encryption: plaintext by default (protected with OS permissions and volume encryption), encrypted when protection is enabled in the app or `FLEET_DB_KEY_FILE`/`FLEET_DB_KEY` is configured. The path may be different for a separately deployed node. |
| `fleet-node.log` | Local sidecar runtime diagnostics | Review and redact before sharing; tokens and GPS trails are not intentionally logged, but operational metadata may appear. |
| `map-cache/` | Public raster map tiles keyed by layer and numeric tile coordinates | No user input reaches file paths; the cache reveals viewed map areas locally. |
| `catalog-cache/` | API catalog JSON (businesses, products, option groups, image URLs) and cached remote media keyed by a hash of the URL | Catalog cache expires after 12 hours and is bounded (8 MiB catalog, 2 MiB per image); it reveals marketplace data you viewed locally. |
| `opentunnel-data/` | OpenTunnel identity and tunnel state | Sensitive local identity material; protect like a credential. |
| `%LOCALAPPDATA%\Lumon` | Versioned app binaries, verified staging files, `update-state.json`, `update.log` | Local install/update state; config, SQLite, and sessions are kept separate. |

Hex-encoded or otherwise transformed fields in local files are not a substitute
for encryption. The app does not encrypt preferences, token files or session
files at rest; the managed Fleet Node database is only encrypted when the
opt-in **Protección de datos** action is enabled. Use OS account protection,
full-disk or volume encryption, screen lock, and prudent backups; do not sync or
share token files, `fleet-node.json`, or database backups without their key.
Losing the key (for example after resetting the Windows credential store or
changing the Windows account) makes an encrypted database unreadable.

## Retention and erasure

### Local data

You can control local data in several ways:

- **Sign out:** removes `session.txt`, clears the stored Backend bearer token,
  clears in-memory account/workspace state, and attempts a best-effort
  server-side sign-out.
- **Ajustes → Borrar datos de sesión:** clears session and commerce state such
  as cart, orders, favorites, notices, recent searches, chat history, and
  drafts. It is not a full data wipe and does not delete local account files or
  the full preferences file.
- **Ajustes → Restablecer preferencias:** resets preferences to defaults and
  clears local merchant and agency records by removing `prefs.txt`.
- **Manual deletion:** close the app and delete files you no longer need, such
  as `prefs.txt`, `accounts.txt`, `email-outbox.txt`, `session.txt`,
  `cloud-token.txt`, `map-cache`, `catalog-cache`, `fleet-node.json`, `fleet-node.sqlite3` with
  its WAL/SHM files, `fleet-node.log`, and `opentunnel-data`. Uninstalling the
  app may leave configuration and data directories behind. If **Protección de
  datos** was enabled, deleting the `lat.pymeshub.desktop` / `fleet-db-key`
  Windows credential (or the key file outside Windows) makes the encrypted
  `fleet-node.sqlite3` unreadable; delete or back up both together.
- **Fleet Administration:** use retention sweeps and the scoped manual delete
  controls to remove selected retained datasets (locations, sessions, invites,
  events, audit, incidents) on the connected Fleet Node or local console store.
  A revoked courier can also be permanently deleted from the Fleet Node roster
  (or from the selected-courier detail); this removes the member record,
  shared profile, devices, sessions, shifts and location trail while keeping
  incidents detached and preserving the audit log.
  Deleting `fleet-node.sqlite3` removes the managed node's local data; deleting
  `fleet-node.json` removes its local admin/report credentials and configuration
  and may leave an orphaned node process or database.
- **Clipboard:** CSV reports copied to the clipboard are controlled by the OS
  and clipboard manager and may be retained or synced by them.

Backups, volume snapshots, filesystem journaling, and clipboard history are
outside the app's deletion control. Delete those separately if your threat
model requires it.

### Backend and Fleet report data

The Backend operator is the controller for data held in the Backend. To request
access, correction, export, deletion, or restriction of Backend-held data, or to
ask about retention and account deletion, contact the operator using the
operator notice at the top of this document.

The app can sign out locally and requests server-side sign-out, but it cannot
erase Backend records beyond the APIs the Backend provides. Deleting data from a
Fleet Node does not automatically delete reports or backups already replicated
to the Backend; contact the Backend operator for those records. Backups and
server logs may persist for the operator's backup and security cycles.

Self-hosted Fleet Node operators handle requests for their own node data. If
you operate a node, you are responsible for honoring applicable access and
deletion requests, securing the database and backups, and configuring retention
consistent with your legal obligations.

### Legal rights

Depending on where you live, you may have rights to access, correct, delete,
port, or object to processing of personal data. Contact the relevant controller
(the Backend operator for Backend data; the Fleet Node operator for node data)
to exercise them. Where a deployment operator is a different entity from the
project maintainers, that operator is responsible for responding.

## Security and children

Security controls are described in [`SECURITY.md`](SECURITY.md). Local files and
tokens are not encrypted at rest by the app; protect them with OS permissions
and volume encryption and do not share configuration directories. Report
suspected vulnerabilities privately through GitHub Security Advisories as
described in `SECURITY.md`.

Registration requires confirmation that the user is 18 years of age or older.
The app is not directed to children, and the project maintainers do not
knowingly collect children's data. If a deployment serves a region with
different age requirements, its operator must adapt the deployment and notices.

## Third-party services and international transfers

A deployment may send data to:

- The configured Backend (account, marketplace, merchant, order, address,
  review, and Fleet report processing), which may host data in other countries
- OpenStreetMap Nominatim for address/place geocoding
- OpenStreetMap Foundation and Esri ArcGIS Online for map tiles
- GitHub Releases for update checks and downloads
- Google, Apple, and passkey/WebAuthn infrastructure for browser sign-in
- OpenTunnel, if enabled, for encrypted tunnel transport
- Email delivery infrastructure used by the Backend for verification codes and
  account messages

These providers process data under their own terms and privacy notices. The
Backend operator is responsible for its own international transfer safeguards
and processor agreements. The repository maintainers do not control those
third-party services.

## Changes

This notice may be updated as the app changes. Material changes will be
reflected in the repository and in release documentation where appropriate.
A Backend or Fleet deployment operator may have its own notice and must keep it
current. Check the effective date at the top and contact the operator for
deployment-specific questions.

The Backend or Fleet operator must publish its own deployment notice before
offering the app to users.
