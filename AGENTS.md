# AGENTS.md — Lumon Desktop

Guidance for engineers and coding agents working in this repository. Lumon
Desktop is a standalone **source-available** desktop application
(`github.com/otnel/lumon-desktop`): use is governed by the MIT License in
`LICENSE` together with the usage restriction in `NOTICE.md`. It is **not
OSI-approved open source** — never call the project “open source” in code,
docs, UI copy, or commits. The desktop crate contains no server code; the
optional self-hosted Fleet Node workspace lives under `fleet/`. No credentials
or private infrastructure are checked in. **Windows-first**: Windows x64 is the
supported build/update path.

## Project

Lumon Desktop is a native **Rust** desktop app built with
[Rune](https://github.com/anomalyco/rune) (GPU-rendered Rust UI framework,
no webview, no JavaScript). It implements the LUMON neighborhood marketplace
for three separate profiles — Cliente (Inicio, Explorar, Pedidos, Favoritos,
Ajustes), Courier admin and Negocio — with five themes (Monocromo default,
Ultramar, Esmeralda, Atardecer, Violeta), the Quiet Interface design system, a
API catalog + disk cache, catalog search, "Para ti" picks, storefronts, product
and checkout flow (delivery ₡1.500 + platform service fee ₡150), order
tracking, temporary customer↔courier chat, notifications, first-run onboarding,
user-entered location, tile-backed maps and local preference persistence.
Current version is 0.4.0; official releases are published on GitHub Releases.

## Module map (fast reference)

- `src/main.rs` — entry, `Role`, `State`, scenes, photo setup, persistence
  wiring, poll hook, icon embedding, app icon, early updater lifecycle.
- `src/view.rs` — titlebar, collapsible sidebar (nav, profile, dynamic version
  footer), floating panels, modal mounting, auth/update overlays, toasts.
- `src/theme.rs` - `ThemeStyle` (Monocromo default, Ultramar, Esmeralda,
  Atardecer, Violeta), `Appearance`, OKLCH-anchored `tokens(dark, style)`,
  `theme::shadow(t)` and the full WCAG contrast test matrix; type scale.
- `src/rune_fx.rs`, `src/fx/*.wgsl` - Rune `ElementShader` Rune Craft Layer:
  linear-light aurora with silk ribbons/grain (optional `Live` pointer),
  liquid-metal Beacon orb, plastic gloss, liquid-metal rim (`metal_ring`) and
  chrome lettering (`holo_text`), plus `aurora_hue`/`metal_frame`/`holo_text`/
  `brand_orb` helpers; five pipelines prewarmed after first frame with unshaded
  fallback.
- `src/ui.rs` — shared Quiet primitives (disclosure, buttons, choice groups,
  section headers, focus helpers, empty block, geometry).
- `src/marketplace_ui.rs` — shared product/business cards and cover photo.
- `src/home.rs`, `src/explore.rs`, `src/storefront.rs`, `src/deals.rs`,
  `src/index.rs` — Cliente discovery: bounded home, search, filters,
  storefront, picks/reorder/recent and the shared catalog index.
- `src/shop.rs`, `src/tracking.rs` — product window, cart, checkout (fees
  ₡1.500 + ₡150, SINPE/cash, card disabled), orders panel, tracking modal.
- `src/location.rs`, `src/map_tiles.rs`, `src/map_cache.rs` — user-entered
  location, four map layers (Mínimo/Oscuro/Calles/OpenStreetMap), attribution,
  zoom/projection and disk tile cache.
- `src/cloud.rs`, `src/auth.rs`, `src/auth_validate.rs`, `src/onboarding.rs`,
  `src/notifications.rs`, `src/chat.rs`, `src/palette.rs`, `src/toasts.rs`,
  `src/photos.rs`, `src/icons.rs`, `src/persistence.rs`, `src/catalog.rs` —
  API/auth/validation, first-run, notices, delivery chat, command palette,
  toasts, images, icons, prefs and catalog overlay; `src/catalog_cache.rs` caches the live API catalog and media.
- `src/transition.rs`, `src/updater/` — update-only WGSL transition and signed
  GitHub Releases updater (manifest signature, SHA-256, staging, rollback,
  `bridge.rs` one-time migration to the persistent shell). Confirmed launches
  prune older installs. `src/shell_identity.rs` registers the shared Windows
  AppUserModelID so taskbar pins resolve to the stable root launcher, not
  `versions/<version>/`.
- `src/merchant.rs`, `src/merchant_ui.rs`, `src/roles.rs`, `src/settings.rs` —
  Negocio console, shared operations primitives, role panels, Ajustes.
- `src/agency.rs`, `src/agency_ops.rs`, `src/fleet_node/` — Courier admin
  agency dashboard, Fleet console (invites, incidents, reports, Administración)
  and the Fleet Node bridge (managed local node, OpenTunnel default, REST +
  WebSocket, trails, profile sync, Core order metrics).

See `CLAUDE.md` for the detailed module and `State` map.

## Mandatory references

Read before changing code or UI:

1. `DESIGN.md` — the design direction (Quiet Interface, five themes, tokens,
   layout, cards, maps, motion, effects).
2. `.agents/skills/lumon-desktop-design/SKILL.md` — UI/UX rules.
3. `.agents/skills/lumon-desktop-engineering/SKILL.md` — Rune/Rust workflow.
   (Mirrored byte-identically in `.claude/skills/`.)

## Non-negotiable rules

### Product

- **Three profiles never mix**: `Cliente`, `CourierAdmin`, `Negocio`. Each has
  its own sidebar, home and content.
- **Real data only**: everything shown comes from the live LUMON API catalog
  (and its on-disk cache) plus merchant-created local businesses/products in
  the runtime catalog (`src/catalog.rs`), catalog indexes in `src/index.rs`,
  fleet node data, or session/account state (`State`). Production builds ship
  no bundled catalog; `#[cfg(test)]` fixtures exist only for tests. No fake metrics, discounts, couriers, order
  KPIs, or testimonials. Local merchant products are owned by the signed-in
  Negocio account and are purchasable by Cliente; courier agencies are
  owner-scoped to the signed-in Courier admin. The Courier admin's Fleet
  console (`src/agency_ops.rs`, `src/agency.rs`, `src/fleet_node/`) is enabled
  for non-technical admins by one click (`Activar servicio`): the desktop
  fetches LUMON API issuer metadata, auto-provisions a local Fleet Node sidecar
  (admin token, tenant ids, loopback port, SQLite path) in the user config
  dir, persists `fleet-node.json`, auto-starts it on launch and connects.
  The managed node defaults to **OpenTunnel** transport (profile `default`,
  route `fleet`), and its one-time invite QR carries the node's public origin.
  Developer env overrides `LUMON_FLEET_NODE_URL` + `LUMON_FLEET_ADMIN_TOKEN`
  remain supported: REST admin endpoints plus the `/fleet/v1/admin/live`
  WebSocket with `Authorization: Bearer` (token never in a URL), node-sourced
  map, roster, metrics, incidents, invites, audit, profile and selected-courier
  trail, live updates, real one-time invite QR/code in memory only, and honest
  connecting/reconnecting/error states. Couriers are added only when an
  authenticated Lumon mobile session redeems a one-time invite via QR or code;
  there is no manual courier add and no sample fleet in product builds. Panel
  metrics are the Fleet Node metrics for those linked couriers (shifts and a
  rolling 10-minute location trail delivered through the configured node
  transport), never invented counts. The node keeps only the last ten minutes
  of GPS for the agency map and purges it automatically; the LUMON Core order
  and delivery KPIs in Reportes are computed by Core and attributed to active
  Fleet shift windows (fetched by the desktop with the signed-in bearer token);
  when Core is unreachable they are shown as unavailable, never invented. The
  connected node replicates structured reports (fleet metrics, incidents with
  description/location, audit) and metrics snapshots to LUMON Core through an
  outbox with acknowledgement and bounded retry (default 90-day retention,
  configurable). Fleet and courier profile sync endpoints
  (`PUT /fleet/v1/admin/profile` and the mobile `PUT /fleet/v1/me/profile`)
  publish the agency identity and optional courier-shared facts. Without a node
  the Courier admin shows honest "Sin servicio" / "Solo datos locales" states —
  never a fake connection or local metrics. Stale or disconnected GPS (>120 s)
  is marked "Sin señal"/offline with its timestamp and never drawn as a live
  pin or presented as current. Invite tokens/QR stay in memory and are never
  persisted or logged. The generated admin token for a managed local node is
  stored only in the user config dir (never in the repo/prefs); env-supplied
  remote tokens stay in memory. Fleet Node SQLite encryption is **opt-in**:
  self-hosted nodes use `FLEET_DB_KEY_FILE`/`FLEET_DB_KEY` (or stdin via
  `FLEET_DB_KEY_STDIN`); managed desktop admins enable it with one click in
  Administración → Protección de datos, which stores the key in Windows
  Credential Manager (`lat.pymeshub.desktop` / `fleet-db-key`) and passes it to
  the sidecar over stdin (never in `fleet-node.json`, env, args or logs). The
  node must fail closed on a missing/wrong key, never recreate or delete an
  existing database, warn at startup when plaintext, restrict DB/WAL/SHM to 0600
  on Unix, and migrate plaintext in place via `sqlcipher_export()` without
  leaving plaintext backups. Backups use the SQLite backup API (`fleet backup`)
  and keep source encryption; `fleet decrypt` / `fleet-node decrypt-db` require
  the key and a stopped node. Reports copy CSV to the clipboard with
  formula-injection mitigation (no disk CSV export; fleet CSV excludes lat/lng;
  the GPS trail is never included in CSV). Revoking a courier (the node's
  courier revoke endpoint, which also closes devices/sessions and ends the
  active shift), permanently deleting a revoked courier record (the node's
  courier delete endpoint, which removes member/device/session/shift/location/
  shared-profile data while detaching incidents and keeping audit), and
  revoking/deleting an invite require confirmation (with reason where
  applicable) and preserve audit; incident consult sheets are
  read-only until the admin chooses a management action. Administración is simplified with
  disclosures: service/connection diagnostics, privacy-and-data cleanup with
  toggle-scoped manual retention deletion, a virtualized audit log, and a
  session-only role preview. Its permission preview (`role_view`) is
  session-only, not multi-user authentication or an OS security boundary, and
  every action guard lives in Rust.
- **Honest states and money**: loading, empty, error, stale and disabled
  states are explicit. Desktop local checkout discloses that no real payment or
  dispatch occurs; card payment is intentionally visible but disabled
  ("Próximamente"). Desktop local orders charge a flat delivery fee of ₡1.500
  (pickup: none) plus a fixed ₡150 platform service fee; pickup and delivery
  stages use their own labels ("Listo para retirar"/"Retirado" vs "En camino"/
  "Entregado"). Only delivery activates courier chat. Destructive session and
  preference resets require explicit confirmation (focus starts on Cancelar).
- **Maps and location** (`src/location.rs`, `src/map_tiles.rs`,
  `src/map_cache.rs`): location is always user-entered (label + lat/lng,
  Nominatim geocode, Windows OS-permission device location); there are no
  hardcoded zone presets, zone pills or pulsing zone rings. Four raster layers:
  Mínimo (default, Esri light gray), Oscuro (Esri dark gray), Calles (Esri
  street), OpenStreetMap (OSM Standard); Esri layers top out at logical zoom 15,
  OSM at 18. The map's layer attribution (Esri credit line + "© OpenStreetMap
  contributors", or "© OpenStreetMap contributors") must remain visible wherever
  the map is rendered, and in Ajustes → Datos. Interactive maps fetch one zoom
  above logical zoom for 2× sharpness, sort missing tiles center-out, fetch in
  parallel on a bounded pool (6 Esri / 2 OSM), persist tiles in a disk cache
  using only layer key + numeric `z/x/y`, and fall back to cached parent/child
  tiles while loading; the bundled Limón raster is only the offline/headless
  fallback. Map markers are the documented accent-fill colour exception via one
  shared descriptor + legend (§5 of `DESIGN.md`). No map shimmer, no hero glow,
  no zone ring.
- **Signed updates only**: current version 0.4.0. The
  updater (`src/updater/`) checks GitHub Releases `manifest.json` +
  `manifest.sig`, verifies the embedded Ed25519 public key, then checks each
  artifact's SHA-256 and exact size before staging under
  `%LOCALAPPDATA%\Lumon\staging`. Never bypass or weaken those checks, never
  add a plain-HTTP production update source, and never persist secrets or
  downloaded staging paths. The signing private key lives only in the GitHub
  Actions secret `UPDATE_SIGNING_KEY`; only the public key is in
  `src/updater/verify.rs`. The launcher/helper manages `versions/<version>/`
  with `lumon-desktop.exe` + `fleet-node.exe`; a version that fails to confirm
  setup rolls back on next launch, and local config, SQLite DBs and sessions
  live outside versioned install dirs and must stay untouched by updates.
  Personal installs run the persistent `lumon-shell.exe` window with versioned
  `runtimes/versions/<version>/lumon-runtime.exe` + `fleet-node.exe` from the
  signed `manifest-v2`; updates snapshot the UI, run the 1.7 s lens and swap the
  runtime in the same window, keeping the window and session alive. The 0.3.2
  bridge migrates older `versions/` installs once; managed MSI installs keep
  the desktop executable. Once a version confirms startup, older
  `versions/<version>/`, `staging/` leftovers and older `runtimes/versions/`
  directories are removed automatically; rollback remains available only until
  the new version confirms. Never delete the active version, user data or
  secrets during cleanup.
  Taskbar pins must stay on the stable root launcher: the desktop and
  `lumon-shell` register the explicit Windows AppUserModelID
  `lat.pymeshub.desktop` before creating any window, and the personal installer
  shortcuts (`resources/windows/setup.iss`) and managed MSI shortcut
  (`resources/windows/managed.wxs`) stamp the same ID, so pins never target a
  `versions/<version>/` executable.
- **Orders, cart, chat messages and addresses** are session-local until the
  order/merchant write APIs are wired. Interactive auth uses the LUMON API
  (`api.pymeshub.lat`, `LUMON_API_URL` override); headless snapshots/scripts
  keep the local auth fallback. Preferences (theme, appearance, motion, map
  layer/detail/follow/sync, user location, sort, business, favorites,
  onboarding, auto-update, Experimental layer flags `experimental_aurora`/
  `experimental_glass`/`experimental_metal`/`experimental_wow` (default ON)
  and `developer_hud` default OFF), merchant local catalog products, agency name and
  local Fleet console records (legacy invites, incidents, audit, retention
  policy and manual retention scope toggles) persist in the user config dir
  (caps: 64 invites, 128 incidents, 256 audit events; retention clamped 7–365
  days). Legacy manual courier/sample prefs are ignored on load. Fleet Node
  data and any clear-text invite token/QR stay in memory. The managed local
  node keeps its generated `fleet-node.json` (admin token + tenant ids) in the
  user config dir. Session-only state (permission preview, filters, open
  modals, drafts, update progress/downloaded paths) is never persisted.
  Update installs live under `%LOCALAPPDATA%\Lumon` (override
  `LUMON_UPDATE_INSTALL_ROOT` for dev/tests) and keep user config separate.
  Never commit tokens, OAuth secrets, signing private keys, or account data.
- **Source-available wording**: UI license copy reads “MIT + NOTICE · código
  disponible”. Do not describe the project as open source.

### Design and motion

- **Canonical selection and geometry** (`DESIGN.md` 1.1 / v0.4 override older
  component notes): selected controls are `accent_soft` + `accent_text` + 1 px
  `accent_border` hairline, never filled accent or accent-only border;
  unselected interactive controls use `control_border`; accent fill is for the
  primary CTA, active progress and active indicators. Cards 16, popovers 18,
  panels 20, dialogs 24, controls 12; buttons 44/40/32; inputs 40. Opaque `on_accent` on accent fills;
  hierarchy from size and weight, not alpha. Use shared `src/ui.rs`,
  `src/marketplace_ui.rs` and `src/merchant_ui.rs` primitives instead of new
  one-off factories; map markers use one shared descriptor and legend.
- **Five themes**: Monochrome (`Monocromo`, dark and white) is the main theme;
  Ultramar (`Color`), Esmeralda, Atardecer and Violeta are additional color
  themes. All support Sistema / Claro / Oscuro appearance. Monochrome is the
  default; all five are visible as radios in Ajustes and onboarding (all themes
  shown at once) and the palette offers direct named theme + appearance actions.
- Accent is for primary actions, selected navigation/categories/tabs, active
  steps, focus, interactive highlights and the documented map-marker exception —
  never decoration.
- Tonal elevation with 1 px hairline borders, plus the shipped Rune Craft
  Layer (`DESIGN.md` section 14, `src/rune_fx.rs`): ambient shell aurora,
  linear-light aurora fields with silk ribbons, liquid-metal Beacon orbs and
  rim frames (`metal_frame`), chrome `holo_text` only on listed brand/hero/
  preview/lab surfaces, plastic gloss on primary/secondary/danger buttons,
  pills, quick-add and keycaps, soft ambient `theme::shadow(t)` on floating
  layers/panels/cards/buttons/keycaps, continuous corners, vector contours/
  curves/orbital arcs, pointer `Live` uniforms, pulsing live/unread status,
  and `BackdropBlur` on modal scrims, glass popovers/panels/dialogs/cards,
  landing pills and the frosted theme-preview/lab chips. Shared primitives in
  `src/ui.rs`, `src/marketplace_ui.rs` and `src/merchant_ui.rs` carry icon caps,
  count chips, medallion empty states, hover rails, glass favourite/quick-add
  controls, status accent rails and token swatches; reuse them rather than
  one-off style factories. Data panels remain opaque; never put glass/aurora/
  blur over data text; no gradient text outside the listed brand surfaces; no
  neon, fire, plasma, electric arcs/CRT or full `rune-fx`/`rune-light` without
  approval. Ajustes → Experimental toggles the four layers at the source
  (defaults ON); Ajustes → Desarrollador hosts the persisted developer HUD and
  live token strip. Debug-only `LUMON_DEV_*` overrides live in `dev_env` and
  are ignored in release builds.
- Interactive controls use Rune SNAPPY motion with fast press feedback
  (<= 90 ms). No delayed hover tweens, no `press_scale` on wide rows, no layout
  springs on product/category grids. Rune Craft loops (landing/onboarding/
  app aurora, preview/hero, landing orbit/glints, onboarding contours, live
  Fleet map halo, unread badge pulse) settle to a still pose under Reduce
  Motion; no map shimmer or conic hero sheen.
- Modals dismiss only on outside click (`.modal_tx(true, …)`), close button,
  or Escape — never when clicking inside the dialog.

### Engineering

- Rust 2024, toolchain `1.99.1`; Rune pinned in `Cargo.toml`. No `unsafe`,
  no new UI framework, no icon library other than inline Lucide geometry.
- Keep element keys stable: tests and automation rely on them.
- Keep `.claude/skills/` and `.agents/skills/` mirrors byte-identical.
- No secrets, tokens, personal data, internal hostnames, internal database or
  table or package names, or private infrastructure details in code, comments,
  docs, or commits.
- License-compatible contributions only: MIT (`LICENSE`) with the usage
  restriction in `NOTICE.md`.

### Docs, credits and asset exclusion

- Public credits surface: `ACKNOWLEDGEMENTS.md` and `THIRD_PARTY_NOTICES.md`
  (referenced from the Ajustes → Datos credits line); `DESIGN.md`, `AGENTS.md`,
  `CLAUDE.md` and both skill mirrors must stay consistent with them and with the
  current code. Do not add internal backend references to any public doc.
- **Project brand assets**: the B3 Beacon mark (`BEACON` in `src/icons.rs`)
  and the application icons/favicons/platform layers (`assets/icons/*`,
  `resources/windows/*`, embedded exe icon) are original LUMON Desktop project
  brand assets under `LICENSE` + `NOTICE.md`; no registered-trademark claim is
  made and they are documented in `ASSETS.md`, not listed as third-party
  credits. Removed historical catalog photos, the old bundled hero photo, and
  `assets/media/*` are not re-imported without documented rights; production
  builds fetch marketplace data and media from the live LUMON API.
- Third-party credits are limited to verified dependencies and services
  (Rune/Anomaly, Inter, Lucide geometry, OpenStreetMap, Esri, Rust ecosystem,
  etc.); keep them accurate and factual.
- `design/`, `docs/internal/`, `docs/private/` and `docs/UI-AUDIT.md` are
  git-ignored; public `docs/` (including `docs/archive/`) is tracked. The
  public design direction is `DESIGN.md`.

### Verification before claiming done

```sh
cargo test --locked
cargo test --locked --workspace --exclude lumon-desktop
```

Named scenes, synthetic catalog records, and demo merchant/agency data are
`#[cfg(test)]` fixtures only; production/dev binaries ship no demo catalog and
the old `--scene`/`--snap` commands are not a valid verification path. UI tests
drive the Rune `Runtime` headless harness through `cargo test`. The legacy
`scripts/perf-scroll.json` script needs a catalog fixture or live cached
catalog; report any performance check you could not run instead of inventing
`over budget 0`.

Updater changes must keep the manifest signature/SHA-256 tests, version
comparison tests, staging/commit tamper test and launcher rollback test green;
release workflows must fail closed when `UPDATE_SIGNING_KEY` is missing.
