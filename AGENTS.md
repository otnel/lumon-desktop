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
Ajustes), Courier admin and Negocio — with seven matte themes
(Carbón default, Crema, Matcha, Terracota, Café, Cobalto, Gris), eight curated accent colors
(Terracota default), the Quiet Interface design system, a API catalog + disk
cache, catalog search, "Para ti" picks, storefronts, product
and checkout flow (delivery ₡1.500 + platform service fee ₡150), order
tracking, temporary customer↔courier chat, notifications, first-run onboarding,
user-entered location, tile-backed maps and local preference persistence.
Current version is 0.5.0; official releases are published on GitHub Releases.

## Module map (fast reference)

- `src/main.rs` — entry, `Role`, `State`, scenes, photo setup, persistence
  wiring, poll hook, icon embedding, app icon, early updater lifecycle.
- `src/view.rs` — titlebar, collapsible sidebar (nav, profile, dynamic version
  footer), floating panels, modal mounting, auth/update overlays, toasts.
- `src/theme.rs` - `ThemeStyle` (Carbón default `Mono`, Crema `Color`, Matcha
  `Emerald`, Terracota `Sunset`, Café `Violet`, Cobalto `Cobalt`, Gris `Gray`;
  keys `mono|color|emerald|sunset|violet|cobalt|gray`; aliases `carbon`, `crema`,
  `matcha`, `oliva`, `terracota`, `cafe`, `cobalt`/`cobalto`/`azul`/`ultramar`,
  `gris`/`gray`/`neutral`/`blanco`/`negro`), `AccentStyle` (eight curated
  accents; Terracota default; keys/aliases incl. `gris`),
  `Appearance`, `tokens(dark, style)` (default Terracota) and
  `tokens_with_accent(dark, style, accent)` (used by `view::view`),
  `accent_swatch(dark, accent)`, OKLCH-anchored warm matte tokens,
  `theme::shadow(t)` warm-black ambient tint and the full WCAG contrast test
  matrix including
  `every_accent_meets_contrast_across_themes_and_appearances`; type scale
  (`DISPLAY` 38/40).
- `src/rune_fx.rs`, `src/fx/aurora.wgsl`, `src/fx/liquid_glass.wgsl` - two
  active/prewarmed `ElementShader`s (`shader_specs()` returns 2 specs): the
  reduced warm `aurora` with silk ribbons/grain (optional `Live` pointer, plus
  `aurora_hue`) and `liquid_glass`, a warm glossy liquid-glass surface used only
  by the floating address box on the location-gate full map
  (`rune_fx::liquid_glass_surface`, theme-tinted ripples/sheen/rim, never
  chrome/metallic, clock only when animated and not Reduce Motion).
  `metal_frame`, `holo_text` and `plastic` are passthroughs returning the
  element unchanged; `brand_orb` (name kept for callers) is a flat theme-tinted
  `BEACON` SVG icon only. `src/fx/liquid_metal.wgsl`, `metal_ring.wgsl`,
  `holo_text.wgsl` and `plastic.wgsl` remain unused and are not compiled in
  (`liquid_metal` code removed).
- `src/ui.rs` — shared Quiet primitives (disclosure, buttons, choice groups,
  section headers, focus helpers, empty block, geometry constants:
  `CARD_RADIUS=18`, `POPOVER_RADIUS=20`, `DIALOG_RADIUS=26`,
  `CONTROL_RADIUS=12`; sidebar/panel `PANEL_RADIUS=22`).
- `src/marketplace_ui.rs` — shared product/business cards (`PRODUCT_CARD_W=212`,
  `PRODUCT_CARD_H=238`, `PRODUCT_PHOTO_H=132`), `chip_row` solid warm chips,
  `catalog_search` (48 px flat matte search with `/` keycap and filter button)
  and cover photo.
- `src/map_home.rs`, `src/home.rs`, `src/explore.rs`, `src/storefront.rs`,
  `src/deals.rs`, `src/index.rs` — Cliente discovery: the default full-bleed
  business map home (`home-map`: saved-location centered tile map, business
  markers, minimal floating card listing businesses and showing a business's
  products inside the card), the classic catalog feed (`home_catalog` via the
  Mapa/Catálogo toggle), search, filters, storefront, picks/reorder/recent and
  the shared catalog index.
- `src/shop.rs`, `src/tracking.rs` — product window, cart, checkout (fees
  ₡1.500 + ₡150, SINPE/cash, card disabled), orders panel, tracking modal.
- `src/location.rs`, `src/map_tiles.rs`, `src/map_cache.rs` — user-entered
  location, the clean signed-in location gate (centered address input ->
  full-window map with floating liquid-glass address box), four map layers
  (Mínimo/Oscuro/Calles/OpenStreetMap), attribution, zoom/projection and disk
  tile cache.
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

1. `DESIGN.md` — the design direction (Quiet Interface, seven themes, tokens,
   layout, cards, maps, motion, effects).
2. `.agents/skills/lumon-desktop-design/SKILL.md` — UI/UX rules.
3. `.agents/skills/lumon-desktop-engineering/SKILL.md` — Rune/Rust workflow.
   (Mirrored byte-identically in `.claude/skills/`.)

## Non-negotiable rules

### Product

- **Three profiles never mix**: `Cliente`, `CourierAdmin`, `Negocio`. Each has
  its own sidebar, home and content.
- **Launch and location gate**: every launch opens the branded landing cover
  (`src/landing.rs`). Signed out it hosts the auth overlay; a restored signed-in
  session still shows the landing briefly (`LANDING_AUTO_ENTER_SECS = 1.15`,
  driven by pure `landing::step_auto_entry` + `advance_auto_entry`) and then
  auto-enters the app. A signed-in account without a saved location opens the
  clean full-window location gate (`location::setup_overlay`, `location_setup`,
  keys `location-setup*`) after the landing exits. Stage one is only the centered
  address input on the plain theme canvas (`location-setup-input-stage`,
  `location-setup-input`, `location-setup-search`, `location-setup-open-map`);
  no LUMON wordmark, beacons, citrus, coconut art or landing decoration. Enter/
  Buscar or "Elegir en el mapa" transitions (opacity + subtle scale) to stage
  two: a full-window interactive map (`location-setup-fullmap`) with a floating
  glossy liquid-glass address box (`location-setup-map-box`,
  `location-setup-glass`: `BackdropBlur` + `rune_fx::liquid_glass_surface`),
  zoom bottom-right, attribution bottom-left and a resolved-address row
  (`location-setup-result`, `location-setup-confirm`). Enter in the focused
  floating input confirms a resolved address (or searches edited text; geocode
  sets `LocationDraft::resolved_label` and editing invalidates it) and a map
  click autosaves; both call `location::apply_draft`, clear both gate stages and
  enter the app. A saved location skips the gate; sign-out resets both stages.
  The floating box's liquid-glass shader clocks only when animated and not
  Reduce Motion.
- **Cliente Inicio = map home**: the default Cliente Inicio view is a
  full-bleed live map (`src/map_home.rs`, key `home-map`, 22 px radius clipped
  to the workspace panel) centered on the saved user location (`user_location`,
  persisted as `location=<hex>|lat|lng`, so the user's entered area survives
  reloads); panning/zooming is session-only. Coordinates come from the public
  business card `lat`/`lng` (the real registered shop point; missing/invalid
  coordinates are never replaced by a placeholder). Every located business is
  plotted at its exact point as an accent-filled marker (`home-map-marker-{idx}`,
  shared `business_marker_style`; no fan-out). A minimal opaque floating card (`home-map-card`, radius 20,
  opaque `panel`, hairline, warm ambient shadow) lists located businesses sorted
  by distance with real metadata; clicking a business row
  (`home-map-business-{idx}`) or marker opens its products inside the card
  (`home-map-detail`, `home-map-products`, `home-map-card-back`; product rows
  open the shared product window). `home-map-fit` recenters on all businesses
  when the saved area has no marker in view. `home-map-card-toggle` minimizes
  the card to a compact `Negocios · N` pill (`home_map_card_open = false`) and
  reopens it, preserving the list/detail view; the overlay carries the Mapa/
  Catálogo segmented toggle (`home-view-toggle`, `home-view-map`,
  `home-view-catalog`); the classic catalog feed (`src/home.rs`,
  `home-scroll`) remains available via Catálogo and has a compact Mapa button
  (`home-view-map`). Also present: attribution (`home-map-attribution`), shared
  marker legend (`home-map-legend`), zoom controls (`home-map-zoom-in`/
  `-out`), recenter (`home-map-locate`), and location pill
  (`home-map-location`, opens the location modal). Applying a new location
  recenters/follows the saved point and clears the card detail; role/session
  switches and sign-out reset the session camera/detail. Card scroll containers
  keep 32 px bottom padding.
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
- **Signed updates only**: current version 0.5.0. The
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
  keep the local auth fallback. Preferences (theme, accent, appearance, motion,
  map layer/detail/follow/sync, user location, sort, business, favorites,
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
  component notes): category/sort/favorite quick chips use solid warm cream in
  dark (charcoal in light) with canvas ink (`marketplace_ui::chip_row`); filter
  rows, choice pills and other controls use `accent_soft` + `accent_text` + 1 px
  `accent_border` hairline, never filled accent or accent-only border;
  unselected interactive controls use `control_border`; accent fill is for the
  primary CTA, active progress and active indicators. Radii: cards 18,
  popovers 20, panels 22, dialogs 26, controls 12 (`ui.rs` constants); buttons
  44/40/32; inputs 40. Opaque `on_accent` on accent fills; hierarchy from size
  and weight, not alpha. Use shared `src/ui.rs`, `src/marketplace_ui.rs` and
  `src/merchant_ui.rs` primitives instead of new one-off factories; map markers
  use one shared descriptor and legend.
- **Seven matte themes**: `Mono` = **Carbón** (default; warm charcoal
  `#121110`, surface `#1B1918`, hover/active `#262321`, cream ink `#F5F2EB`;
  light paper `#F7F5F0`/`#FFFFFF`), `Color` = **Crema**, `Emerald` =
  **Matcha**, `Sunset` = **Terracota**, `Violet` = **Café**, `Cobalt` = **Cobalto**
  (deep cobalt blue ink surfaces), `Gray` = **Gris** (neutral white/black/gray
  surfaces and ink, no warm tint). Option keys
  (`theme-mono|color|emerald|sunset|violet|cobalt|gray`), enum variants and the
  `next()` cycle run Mono -> Color -> Emerald -> Sunset -> Violet -> Cobalt ->
  Gray -> Mono; aliases `carbon`, `crema`, `matcha`, `oliva`, `terracota`,
  `cafe`, `cobalt`/`cobalto`/`azul`/`ultramar`, `gris`/`gray`/`neutral`/
  `blanco`/`negro` work in palette/env/persistence (legacy `ultramar` now
  resolves to Cobalto, not Crema). All seven
  support Sistema / Claro / Oscuro appearance; onboarding shows all seven as
  radios at once, Ajustes selects them from the Tema dropdown (see below), and
  the palette offers direct named theme + appearance actions. Semantic soft
  status tokens use 10% alpha; warning amber, success sage/olive, danger warm
  red, info warm blue; secondary text `#B8AFA4` dark / `#645B53` light; WCAG
  thresholds and contrast matrix unchanged.
- **Accent customization**: `theme::AccentStyle` adds eight curated accents,
  all WCAG-validated by
  `theme::contrast_tests::every_accent_meets_contrast_across_themes_and_appearances`
  across all 7 themes × dark/light: **Terracota** (default; key `terracota`;
  dark accent `#CC4A12` / light `#C2410C`; white ink), **Cobre** (`cobre`;
  dark `#B06131` / light `#A65324`; white ink), **Cayena** (`cayena`; dark
  `#CE443A` / light `#B3261E`; white ink), **Azafrán** (`azafran`; dark
  `#E0A12E` with dark ink `#241503` / light `#855600` with white ink),
  **Oliva** (`oliva`; dark `#7E9B4E` with dark ink `#12170A` / light `#4F6B2A`
  with white ink), **Vino** (`vino`; dark `#C0486C` / light `#8F2947`;
  white ink), **Cobalto** (`cobalto`; dark `#3B6EEA` / light `#2557C7`;
  white ink; cobalt blue) and **Gris** (`gris`; dark `#DCDCDC` with `#111111`
  ink / light `#171717` with white ink; neutral black/white/gray). Each supplies accent, hover, press, accent_text,
  accent_soft/wash (16%/9% dark, 12%/8% light), accent_border,
  accent_indicator, on_accent and focus. `theme::tokens(dark, style)` remains
  the default Terracota palette (Gray uses its neutral ink and Gray base
  accent); `theme::tokens_with_accent(dark, style, accent)`
  is used by `view::view`; `theme::accent_swatch(dark, accent)` feeds pickers.
  `State.accent` defaults to Terracota and `State::set_accent` updates all
  buttons, indicators, cart count, badges, focus and the theme preview
  instantly. Persistence writes `accent=<key>` (`AccentStyle::key()`/
  `from_key()` with aliases such as `terracotta`, `copper`, `rojo`, `tomate`,
  `azafrán`, `ambar`, `verde`, `matcha`, `borgona`, `cobalt`/`azul`/`ultramar`,
  `gris`/`gray`/`neutral`/`blanco`/`negro`); the command palette offers
  `Usar acento <label>` actions with keywords. Ajustes → Preferencias uses
  compact dropdown buttons inside the Estilo block instead of inline grids:
  `settings-theme-dropdown` (mini dark/light swatch + current theme) and
  `settings-accent-dropdown` (swatch dot + current accent), each opening a
  window-root anchored menu (`theme-dropdown-menu` / `accent-dropdown-menu`)
  with option keys `theme-mono`, `theme-color`, `theme-emerald`, `theme-sunset`,
  `theme-violet`, `theme-cobalt`, `theme-gray` and `accent-terracota`,
  `accent-cobre`, `accent-cayena`, `accent-azafran`, `accent-oliva`,
  `accent-vino`, `accent-cobalto`, `accent-gris`; a transparent
  `settings-dropdown-dismiss` layer closes the menu on outside click. The
  dropdowns adapt to theme/appearance, and "Restablecer tema" plus the
  Preferences reset restore Terracota (along with Carbón/Sistema).
- **Marketplace surfaces**: Home hero (`src/home.rs`) is wide 192 px / compact
  144 px with the 50/50 copy-left/photo-right split preserved, no contours/
  glints/divider/metal rim, reduced warm aurora under a veil, amber dot +
  "SELECCIÓN DEL BARRIO", `DISPLAY` 38/40, primary accent "Ver producto →"
  (default Terracota) with `on_accent` ink, warm "Explorar" secondary, subtle
  translucent price pill (`canvas` 62% + hairline) bottom-left over the photo
  and glass-style circular arrows/counter/dots with accent active dot. Search
  is 48 px, flat matte `panel` fill with 1 px hairline and no shadow, `/`
  keycap and sliders filter button on the right (Enter submits; filter opens
  Explorar with filters visible). Product cards (`marketplace_ui.rs`, shared by
  Home/Explore/Storefront/Favorites) are 212×238 (photo 132) with opaque
  `panel`, radius 18, hairline + ambient shadow, photo inset 6 px with 10 px
  radius and subtle warm scrims, 32 px glass heart top-right (accent fill when
  saved), 32 px quick-add/options circle bottom-right on the photo (accent `+`
  direct add or translucent dark sliders for options), meta below with name (2
  lines), real business · category caption, price bottom-left and `accent_text`
  "N opciones ›" or chevron bottom-right; no top meta divider; card height
  keeps price/options visible in the initial 1280×800 Home view. Business
  cards share inset 6 px/radius 10 photo and opaque panel. Storefront/Explore
  virtual layouts use the shared `PRODUCT_CARD_H`. Offer cards are 108 px high
  and pick cards 104 px high with opaque `panel`; the storefront banner uses a
  warm-black scrim.
- **Sidebar composition is fixed**: brand slot, nav, profile and version line
  keep the same order and positions; only finish changes. Sidebar is
  transparent over the root canvas/aurora (same tone as the surrounding shell;
  no fill or right divider, matching the former/OpenCode-like shell layout).
  Active pill is `control_strong` + 3 px `accent_indicator` rail (default
  Terracota); brand mark is the flat `BEACON` SVG; avatar is neutral; active
  badge uses the selected accent. Workspace `panel_shell` is the slightly
  differentiated opaque `workspace` surface (`canvas.mix(panel, 0.55)`) with a
  1 px `panel_border` hairline, 22 px radius and soft ambient shadow so the
  panel reads as a floating surface inside the shell. Cards/controls use opaque
  `panel`; settings section cards, theme swatches, preview and pills are flat
  opaque `panel`/`control` with hairlines and NO drop shadow (crisp borders,
  nothing clipped by the settings scroll viewport).
- Accent is user-selectable (default Terracota) and reserved for primary
  actions, selected navigation/categories/tabs, active steps, focus,
  interactive highlights and the documented map-marker exception — never
  decoration; no coloured accent glow shadows on primary buttons, cart badge,
  toggles, selected chips, theme swatches or panels.
- **Warm matte materials and aurora** (`DESIGN.md` section 14,
  `src/rune_fx.rs`): two shaders are active/prewarmed
  (`rune_fx::shader_specs()` returns 2 specs): the reduced warm `aurora`, used
  for landing, onboarding, settings preview, home hero and app ambience, and
  `liquid_glass` (`src/fx/liquid_glass.wgsl`, `rune_fx::liquid_glass_surface`),
  used only by the floating address box on the location-gate full map (warm
  theme-tinted liquid ripples, top sheen and rim; never chrome/metallic; clock
  only when animated and not Reduce Motion, still glossy pose otherwise).
  Metallic/gamer effects are gone from visible UI: `metal_frame`, `holo_text` and `plastic`
  are passthroughs returning the element unchanged; `liquid_metal` orb/spec
  code is removed; `brand_orb` (name kept for callers) is a flat theme-tinted
  `BEACON` SVG icon only (no circle, shader, shadow or animation). Existing
  `src/fx/liquid_metal.wgsl`, `metal_ring.wgsl`, `holo_text.wgsl` and
  `plastic.wgsl` are unused/not compiled in. Surfaces are matte/opaque with
  1 px hairlines, continuous corners and soft warm-black `theme::shadow(t)`
  (dark alpha .44, light .12). `BackdropBlur` remains only on modal scrims
  (sigma 10), the theme-preview/lab glass tile when `experimental_glass` is
  enabled, and the location-gate floating address box over the full map; keep
  blur off repeated cards/rails/controls/search/popovers/toasts.
  Titlebar Comandos/Avisos/Carrito capsules use flat opaque `control` fill +
  `panel_border` hairline with no shadow, the Ctrl K keycap is flat, and the
  command palette top line is a flat 1 px `panel_border` hairline (no accent
  glow). Onboarding band has reduced warm aurora + accent wash + vector
  contours with no radial glow or conic sheen; the landing wordmark has no
  text shadow and landing glow loops honor Reduce Motion. Shared primitives in `src/ui.rs`,
  `src/marketplace_ui.rs` and `src/merchant_ui.rs` carry icon caps, count
  chips, medallion empty states, hover rails, chip rows, status accent rails
  and token swatches; reuse them rather than one-off style factories. Never
  put glass/aurora/blur over data text; no gradient text outside the listed
  brand surfaces; no metallic/gamer gloss/rims/chrome lettering/colored glows,
  neon, fire, plasma, electric arcs/CRT or full `rune-fx`/`rune-light` without
  approval. Ajustes → Experimental toggles the four layers at the source
  (defaults ON; keys stay `settings-exp-*`/`experimental_*`; labels "Cristal
  cálido" for `settings-exp-metal-row`/`experimental_metal`, "Contraste
  editorial" for `settings-exp-wow-row`/`experimental_wow`, "Cristal y
  desenfoque" for glass, "Campo aurora Rune" for aurora). Ajustes →
  Desarrollador hosts the persisted developer HUD (default OFF), active layers
  "Aurora · Cristal · Cálido · Contraste" ("Contraste" is the `experimental_wow`
  label; lab tile stays "Wow"/"Sombra cálida"), theme row (e.g. "Carbón ·
  Sistema"), "Ritmo de cuadros" row "60 fps · 120 Hz · 15 Hz" (ambient 60 fps,
  display-refresh interaction, unfocused 15 Hz), live fps and live token strip.
  The theme preview reflects the selected accent and its glass chip only blurs
  when `experimental_glass` is on. Debug-only
  `LUMON_DEV_*` overrides live in `dev_env` and are ignored in release builds.
- Interactive controls use Rune SNAPPY motion with fast press feedback
  (<= 90 ms). No delayed hover tweens, no `press_scale` on wide rows, no layout
  springs on product/category grids. Warm aurora loops (landing/onboarding/
  settings preview/hero/app ambience), live Fleet map halo and unread badge
  pulse settle to a still pose under Reduce Motion; landing glow loops honor
  Reduce Motion and the wordmark has no text shadow; onboarding band has no
  radial glow or conic sheen; hero has no conic sheen, contours or glints; no
  map shimmer or zone ring.
- **Scroll and view state**: Home (`home-scroll`), Explore results, Storefront,
  Favorites, Settings, merchant pages, product window, cart/fulfillment/
  payment/review/done checkout steps, orders and tracking scrollers keep 32 px
  bottom padding so bottom rows/prices are never cut off. The map-home card
  scrollers (`home-map-businesses`, `home-map-products`) keep 32 px bottom
  padding too. Explore mounts one opaque panel view per navigation (no ghosting
  of the previous view).
- **Frame pacing**: `AMBIENT_FPS = 60.0` and `UNFOCUSED_FPS = 15.0` in
  `src/main.rs`; Rune steered pacing keeps scroll/navigation/pointer/key input
  at display rate (120 Hz on 120 Hz panels, 60 Hz on 60 Hz panels). Only the
  aurora and location-gate liquid-glass shaders are clocked (when animated and
  not Reduce Motion); passthroughs and static surfaces add no shader pass.
  Measure live fps via the
  developer HUD (`diagnostics::live_fps`); Ajustes → Desarrollador shows the
  60 fps / 120 Hz / 15 Hz pacing row.
- **Horizontal strips** (`ui::rail` + `ui::rail_nav`): never rely on a hidden
  scrollbar. Every horizontal rail must translate wheel/trackpad vertical
  gestures into horizontal scroll, support mouse drag, and expose accessible
  prev/next buttons in its section header; keep keys `…-nav-prev`/`…-nav-next`.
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
