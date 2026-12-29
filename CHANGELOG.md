# Changelog

All notable changes to Lumon Desktop are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
semantic versioning.

Lumon Desktop is source-available software: the original source code and
documentation are licensed under the MIT License together with the usage
restriction in `NOTICE.md`. It is not OSI-approved.

## [0.4.0] - 2026-12-28

### Added

- **Theme 2.0** - five OKLCH-anchored theme identities (Monocromo, Ultramar,
  Esmeralda, Atardecer, Violeta) with tinted neutral ladders in dark and light,
  new `control_border`/`accent_border`/`accent_indicator` tokens, semantic
  status colours and accents retuned to meet WCAG AA on every surface and
  alpha-composited soft tint; a full contrast test matrix (text, captions,
  accent_text, statuses, on_accent, focus and 3:1 interactive boundaries).
  Theme pickers are radio groups with full radiogroup semantics; onboarding
  shows all six themes at once with dark/light colourway dots; the command
  palette offers direct named theme and Sistema/Claro/Oscuro appearance
  actions; Ajustes shows larger dark/light mini-window swatches, configurable
  taglines and a live `theme-preview` sample card. Focus/label/selection drift
  fixed across screens (selected hairline `accent_border`, `control_border` on
  inputs/secondary buttons/switches, reset focus returns to the opening button).
- **Rune Craft Layer** - five prewarmed Rune `ElementShader` WGSL passes in
  `src/rune_fx.rs` + `src/fx/*.wgsl` with token/ink fallbacks: linear-light
  aurora with flowing silk ribbons, soft sheen and deterministic grain (ambient
  shell `app-aurora`, landing with pointer `Live`, onboarding band, home hero,
  theme preview, lab tiles); polished liquid-metal Beacon orbs everywhere the
  brand appears; `metal_ring` liquid-metal rims around the hero, primary CTAs,
  theme preview, lab button and update restart; `holo_text` chrome lettering on
  landing/auth wordmarks, onboarding heading, preview headline and lab tile;
  plastic gloss on primary/secondary/danger buttons, pills, quick-add and
  keycaps. `BackdropBlur` + translucent panel fills on modal/palette scrims,
  glass popovers/dialogs/cards, landing pills, toasts, settings cards and chips.
  Hero gains an eyebrow glass chip, vector contours, looping glints, slide
  counter, glass arrows/dots, photo edge blend and accent price dot; extra
  vector contours/right wash and orbital arcs enrich onboarding and landing.
- **Cozy polish pass** - Space Grotesk (bundled variable sans, 300-700) is now
  the default UI family (OpenMono and Inter stay selectable); Monocromo is
  retuned to warm ink-and-paper darks and warm paper lights with champagne
  accents while remaining near-neutral; shadows are softer, radii more generous
  (cards 16, popovers 18, panels 20, dialogs 24, controls 12), ambient aurora
  intensities are calmer, selected nav pills use accent-soft tint, and the
  liquid-metal orb/rim, satin holo lettering, hero eyebrow copy ("Selección del
  barrio") and glass surfaces are gentler and more finished.
- **Ecosystem detail pass** - shared `ui.rs`/`marketplace_ui.rs`/`merchant_ui.rs`
  primitives carry icon caps, selected dots, circled chevrons, count chips,
  layered medallion empty states, hover accent rails, glass favourite buttons,
  quick-add, photo gloss/scrims, hairline meta dividers, metric value
  rails, glossy switches and glass modal shells; titlebar controls, search
  fields, notifications, command palette, toasts, onboarding feature tiles,
  auth rail fact card, shop dialogs/buttons, settings nav/cards and update
  popovers/notices all share the same Rune materials.
- **Experimental y Desarrollador** - two new Ajustes sections: Experimental
  (four live Rune Lab preview tiles + persisted Campo aurora Rune, Cristal y
  desenfoque, Metales líquidos, Intensidad cinematográfica toggles, all ON by
  default, plus reset) and Desarrollador (persisted developer HUD overlay with
  theme/mode/GPU/active layers/measured p95 or honest dash, version/renderer/
  theme/layer values and a live token colour strip). Experimental flags and
  `developer_hud` persist in the user config; debug-only `LUMON_DEV_*` visual
  overrides are ignored in release builds.
- **60 fps ambient + 120 Hz interaction pacing and reachable horizontal rails** -
  ambient animation is capped at 60 fps (`AMBIENT_FPS = 60.0`) with unfocused
  windows at 15 Hz (`UNFOCUSED_FPS = 15.0`); Rune's steered pacing lifts the cap
  for pointer, wheel, key and touch input so scrolling, navigation and direct
  interaction follow the display refresh rate (120 Hz on 120 Hz panels, 60 Hz
  on 60 Hz panels). The
  developer HUD shows the measured live drawn-frame rate (`diagnostics::live_fps`,
  honest `— fps` while idle/headless) and Ajustes → Desarrollador lists the
  active `Ritmo de cuadros`. Every horizontal strip (categories, businesses,
  offers, picks, recent, reorder, storefront categories and active filters) now
  translates wheel/trackpad gestures to horizontal scroll, supports mouse drag
  and has accessible header prev/next buttons (`ui::rail_nav`).
- **Performance pass for 60–120 Hz interaction** - `BackdropBlur` is reserved for modal scrims
  (sigma 10), the theme-preview glass chip and the lab crystal tile; repeated
  cards, favourite hearts, badges, hero controls, titlebar buttons, search
  fields, popovers, notifications, toasts, settings cards and the developer HUD
  use fast translucent surfaces. Product quick-add drops its per-card shader
  pass; large/primary metal rims and `holo_text` lettering are static satin
  passes (no per-frame clock), leaving animation to aurora fields, orbs,
  glints/orbit loops and status pulses.

### Changed

- **Warm matte editorial food-marketplace redesign** - replaced the cool
  metallic styling with six matte palettes: **Carbón**
  (default, `Mono`; warm charcoal `#121110` / `#1B1918`, hover/active `#262321`,
  cream ink `#F5F2EB`, light paper `#F7F5F0`/`#FFFFFF`), **Crema** (`Color`),
  **Matcha** (`Emerald`), **Terracota** (`Sunset`), **Café** (`Violet`) and
  **Cobalto** (`Cobalt`, deep matte cobalt blue ink surfaces added alongside the
  five warm themes), with option keys
  (`theme-mono|color|emerald|sunset|violet|cobalt`), `ThemeStyle::ALL` order and
  `next()` cycle running Mono -> Color -> Emerald -> Sunset -> Violet -> Cobalt
  -> Mono, and aliases `carbon`, `crema`, `matcha`, `oliva`, `terracota`,
  `cafe`, `cobalt`/`cobalto`/`azul`/`ultramar` in palette/env/persistence
  (legacy `ultramar` now resolves to Cobalto). All themes default to the
  Terracota accent/action (dark `#CC4A12`/hover `#C7440D`/press `#B83B09`;
  light `#C2410C`/`#A8360A`/`#8F2D07`; white `on_accent`; seven accents are
  user-selectable — see Custom accent colors below), 10% alpha semantic soft
  tints, warm status colours and secondary text `#B8AFA4` dark / `#645B53`
  light; the WCAG contrast matrix thresholds are unchanged and pass. Metallic/
  gamer effects are gone from visible UI: `metal_frame`, `holo_text` and
  `plastic` are passthroughs, `liquid_metal` orb/spec code is removed,
  `brand_orb` is a flat theme-tinted BEACON SVG icon only, and two shaders are
  active/prewarmed (`rune_fx::shader_specs()` returns two specs): the reduced
  warm `aurora` and `liquid_glass` (only the location-gate floating address
  box); legacy
  `src/fx/{liquid_metal,metal_ring,holo_text,plastic}.wgsl` files remain unused
  and are not compiled in. Surfaces are opaque matte with 1 px hairlines and
  soft warm-black `theme::shadow(t)` (dark alpha 0.44 / light 0.12); radii are
  cards 18, popovers 20, panels 22, dialogs 26, controls 12. Sidebar keeps its fixed
  composition and stays transparent over the canvas/root aurora (same tone as
  the surrounding shell, no fill or right divider), with `control_strong` active
  pill + 3 px accent rail, flat SVG Beacon, neutral avatar and accent active
  badge; workspace `panel_shell` uses the subtly differentiated opaque
  `workspace` surface (`canvas.mix(panel, 0.55)`) + 1 px hairline + ambient
  shadow; cards/controls remain opaque `panel`;
  product/business cards are opaque `panel` with 6 px inset radius-10 photos,
  32 px glass heart (accent fill when saved) and quick-add/options circle on
  the photo, price + `accent_text` options/chevron meta below; cards are
  212×238 with 132 px photos and shared `PRODUCT_CARD_H` for virtual layouts.
  The Home hero is 192 px wide (144 compact) with a 50/50 copy/photo split,
  reduced warm aurora under a veil, amber dot + "SELECCIÓN DEL BARRIO",
  DISPLAY 38/40, default-Terracota accent "Ver producto →" CTA, warm
  "Explorar" secondary, translucent `canvas` 62% price pill and glass-style
  circular controls; search
  is a 48 px flat matte panel with `/` keycap and sliders filter button
  (Enter submits; filter opens Explorar filters). Quick chips use solid warm
  cream/charcoal via `marketplace_ui::chip_row` with canvas ink while other
  selected controls keep `accent_soft`; no coloured glow/halo on buttons/panels;
  `BackdropBlur` is limited to modal scrims (sigma 10), the theme-preview/lab
  glass tile and the location-gate floating address box. Home, Explore results,
  Storefront, Favorites, Settings and
  merchant scrollers gain 32 px bottom padding and Explore mounts one opaque
  view per navigation. Ajustes → Experimental keeps the persisted
  `experimental_*` / `settings-exp-*` keys with new labels "Cristal cálido"
  (`settings-exp-metal-row`, "Superficies mate y marca plana con luz cálida,
  sin reflejos metálicos"), "Contraste editorial" (`settings-exp-wow-row`, "Más
  profundidad y movimiento en auroras y acentos Rune") and lab tiles "Cálido"/
  "Marca plana" and "Wow"/"Sombra cálida"; Desarrollador shows layers "Cálido",
  theme row, `Ritmo de cuadros` `60 fps · 120 Hz · 15 Hz` and live fps, HUD
  persisted off by default. This bullet supersedes the metallic Rune Craft and
  Monocromo details in the Added section above for the shipped 0.4.0 build.
- **Launch auto-entry and two-stage location gate** - every launch (including a
  restored signed-in session) opens the branded landing; signed-in sessions
  auto-enter after `LANDING_AUTO_ENTER_SECS = 1.15` (`landing::step_auto_entry`).
  Accounts without a saved location get a clean full-window gate: first only
  the centered address input on the plain canvas; Enter/Buscar transitions
  (opacity + subtle scale) to a full-window interactive map with a floating
  glossy liquid-glass address box (`rune_fx::liquid_glass_surface`,
  `BackdropBlur`, theme-tinted ripples/sheen/rim, still under Reduce Motion).
  Resolved searches center/pin the map and show a confirm row (Enter in the
  focused box or "Usar" applies; `LocationDraft::resolved_label` invalidates on
  edit); map clicks pick and autosave; saved locations skip the gate.
- **Custom accent colors** - `theme::AccentStyle` adds seven curated accents:
  Terracota (default), Cobre, Cayena, Azafrán, Oliva, Vino and Cobalto (cobalt
  blue; `#3B6EEA` dark / `#2557C7` light, white ink). Each supplies
  dark/light accent, hover/press, accent_text, accent_soft/wash (16%/9% dark,
  12%/8% light), accent_border, accent_indicator, on_accent and focus tokens,
  all validated by
  `theme::contrast_tests::every_accent_meets_contrast_across_themes_and_appearances`
  across every theme × appearance. `theme::tokens(dark, style)` stays the
  default Terracota palette; `theme::tokens_with_accent(dark, style, accent)`
  is used by `view::view`; `theme::accent_swatch(dark, accent)` feeds pickers.
  `State.accent` (default Terracota) and `State::set_accent` update buttons,
  indicators, cart count, badges, focus and theme preview instantly; prefs
  persist `accent=<key>` (`AccentStyle::key()`/`from_key()` with aliases);
  command palette offers `Usar acento <label>` actions with keywords. Ajustes →
  Preferencias adds a "Color de acento" row inside the Estilo block
  (`accent-style-row`, radiogroup `accent-pills`, keys `accent-terracota`,
  `accent-cobre`, `accent-cayena`, `accent-azafran`, `accent-oliva`,
  `accent-vino`, `accent-cobalto`) with theme/appearance-adaptive swatches; six
  themes render one row at >= 1120 px or 3 x 2 below; seven accents render one
  row at >= 1240 px or a 4-column grid (4 + 3 with trailing spacer) below; "Restablecer tema" and
  the Preferences reset restore Terracota. Covered by
  `settings_accent_picker_switches_persists_and_resets`,
  `palette_sets_named_accent`, accent round-trip and contrast tests.
- **Flat chrome and warm matte polish** - removed accent-coloured glow shadows
  from primary buttons, cart badge, toggles, selected chips and theme swatches;
  titlebar Comandos/Avisos/Carrito capsules are flat opaque `control` fill +
  `panel_border` hairline (no shadow) with a flat Ctrl K keycap; command palette
  top line is a flat 1 px hairline (no accent glow); onboarding band has no
  radial glow or conic sheen; landing wordmark has no text shadow and landing
  glow loops honor Reduce Motion; theme preview `BackdropBlur` is gated by
  `experimental_glass`; the developer active-layer label for `experimental_wow`
  is "Contraste" (view + settings). Offer cards are 108 px and pick cards
  104 px with opaque `panel`; storefront banner uses a warm-black scrim; product,
  cart, fulfillment, payment, review, done, orders and tracking scrollers gain
  32 px bottom padding. Local dead storefront card constants removed. Landing
  pointer motion uses only safe `Live` layers (aurora pointer uniform, per-icon
  far/mid offsets, one composed coconut world pan/tilt) to eliminate GPU tile
  cuts. Settings cards/swatches/preview/pills are flat hairlines with no drop
  shadow, use the full available width (no 820 px cap), compact vertical spacing
  and responsive grids so borders stay crisp in the scroll viewport.
- **Faster startup and in-window shell updates** - the persistent shell now
  spawns the runtime before creating its window/Rune renderer and the runtime
  answers the handshake before initializing Rune/wgpu, so both bootstrap in
  parallel; the startup update check is deferred 1.2 s. Signed `manifest-v2`
  updates now also stage the `shell` artifact and install it for the next
  natural launch by renaming the running shell aside, keeping the current
  window open and updating without a restart. Window caption controls in the
  shell-hosted titlebar stay right-aligned when the sidebar is collapsed or in
  non-Cliente profiles. The shell compositor samples runtime frames as
  non-sRGB bytes matching Rune's sRGB-blend surface target, restoring exact
  contrast and colors; the 0.3.3 to 0.4.0 runtime update also syncs the new
  shell binary in the background for the next natural launch.

## [0.3.3] - 2026-12-28

### Fixed

- **Persistent shell runtime state location** - the 0.3.2 bridge and personal
  installer wrote `runtime-state.json` at the install root instead of
  `runtimes/runtime-state.json` (the shell updater's install root), so a
  migrated install could start the shell without a runtime and prune the
  committed runtime directory. Both now use `runtimes/runtime-state.json`, the
  installer cleans the stray root file, runtime cleanup only removes versions
  older than the active one (preserving newer staged generations), and the
  shell retries starting the runtime if none is available.
- **Config and data safety** - keeps user preferences, databases, sessions and
  existing `versions/` cleanup behavior unchanged.

## [0.3.2] - 2026-12-28

### Added

- **Updates without closing the window** - personal installs now run the
  persistent `lumon-shell.exe` window with versioned `lumon-runtime.exe`
  generations. Accepting an update snapshots the running UI, prepares the next
  runtime alongside, plays the existing 1.7 s lens and swaps frames in the same
  window without closing or reopening it. The shell owns signed `manifest-v2`
  runtime updates, periodic and manual checks, updater status in Ajustes,
  single-instance and `pymeshub://` deep-link forwarding, custom window
  controls, runtime crash recovery and Fleet Node packaging in each runtime
  directory. The 0.3.1 to 0.3.2 migration is a one-time bridge restart;
  subsequent updates stay in the same window. Managed MSI installs keep the
  desktop executable.
- **Cifrado en Ajustes** - a new Cifrado section in Ajustes exposes the Fleet
  Node SQLCipher database protection (status, enable, disable/confirmation,
  key-loss recovery) outside the Courier admin Administración panel, with
  searchable "cifrado", "encriptación", "SQLCipher" and credentials keywords.
- **Automatic old-version cleanup** - after a version confirms startup, older
  `versions/<version>/` directories and abandoned `staging/` downloads are
  removed automatically; shell commits prune older `runtimes/versions/`
  directories. Automatic rollback still works while the new version has not
  confirmed yet.

## [0.3.1] - 2026-12-28

### Added

- **Stable taskbar pin across updates** - the desktop and `lumon-shell`
  register the explicit Windows AppUserModelID `lat.pymeshub.desktop` before
  creating a window, and the personal installer (`resources/windows/setup.iss`)
  and managed MSI (`resources/windows/managed.wxs`) stamp the same ID on their
  shortcuts. Windows now pins the stable root launcher instead of a
  `versions/<version>/` executable, so a pinned LUMON icon keeps working after
  updates without re-pinning.
- **Opt-in Fleet Node database encryption** - the Fleet Node is built with
  SQLCipher; self-hosted operators configure `FLEET_DB_KEY_FILE` /
  `FLEET_DB_KEY` (with in-place plaintext migration, fail-closed wrong key,
  0600 file permissions, startup warning when plaintext, `fleet key generate`,
  WAL-safe `fleet backup` and `fleet decrypt`, plus `fleet-node decrypt-db`),
  while managed desktop admins get a one-click **Administración → Protección de
  datos** action that stores the key in Windows Credential Manager and passes it
  to the sidecar over stdin. New authenticated admin routes
  `/fleet/v1/admin/storage` and `/fleet/v1/admin/shutdown`.

## [0.3.0] - 2026-12-28

### Added

- **Premium discovery and performance** - promotion cards from
  `catalog.promotionDiscovery` load and render on commercial discovery
  surfaces; catalog storage uses `Arc`-backed records with stable
  business/product IDs; Ajustes > Rendimiento exposes live resource
  measurements; the update lens no longer captures full-window textures
  outside updates; Windows installers are built with pinned Inno Setup and
  WiX toolchains.
- **Scalable catalog and opt-in personalization** - debounced global product
  search pages `products.list` by cursor on Inicio and Explorar; favorites,
  cart lines, orders, recommendations and analytics resolve through stable
  product IDs; `recommendations.*` API procedures and Ajustes > Personalización
  provide explicit consent, 90-day event retention, feedback and data deletion.
- **Courier admin operations** - the Fleet Node panel prioritizes connection
  freshness, on-shift availability and active incidents; incidents sort by
  status, severity and recency; the searchable roster is virtualized and syncs
  selection with the live map.
- **Native hot-swap shell/runtime bridge** - `lumon-shell` and
  `lumon-runtime` compile the real Rune app in a versioned windowless runtime
  with snapshot restore, input forwarding, the 1.7 s update lens and signed
  manifest-v2 runtime staging. CI now builds both artifacts, release publishing
  attaches `lumon-runtime.exe` and `lumon-shell.exe`, and signs
  `manifest-v2.json`/`manifest-v2.sig` alongside legacy schema-1 manifests.
  The shell-owned session vault and full production chrome remain follow-up
  work.
- **Installer functional verification** - Windows CI verifies
  `Lumon-Setup-x64.exe` and `Lumon-x64.msi` installation, upgrade from 0.2.2,
  repair, cross-edition guards, uninstall and `pymeshub://` deep-link
  registration before publishing the release artifact.
## [0.2.2] - 2026-12-27

### Added

- **Fleet courier deletion** - Courier admins can permanently delete a revoked
  courier from the Fleet Node in Couriers and in the Panel detail after
  confirmation. The node removes the member, shared profile, devices, sessions,
  shifts and location trail while detaching incidents and retaining audit
  records; the same courier can rejoin later with a fresh invitation.
- **Explicit CPU-first rendering** - Rune's rendering policy is explicit:
  default Auto starts on the CPU painter and hands over to a hardware GPU when
  available, while **Ajustes → Rendimiento → Solo CPU** persists
  `renderer=cpu` and launches with `CpuFirst::Only` on the next start. Settings
  shows the actual CPU/GPU status, and the update transition falls back to an
  instant cut when no GPU compositor is active.
- **Preferences layout and font picker** - Ajustes is now a full-page
  preferences surface with its own left navigation, search and grouped
  sections rendered as label/description rows in a rounded card. The new font
  picker lists bundled and installed system families with variant counts and a
  preview strip for the active family, applies the choice immediately and
  persists `font_family`. OpenMono (five variants) remains the default.
- **Shared courier profile details** - Fleet profile sync now carries member
  ID, vehicle plate and cédula alongside name, contact, vehicle and zone.
  Profile updates are broadcast as `member.profile_updated`, the desktop
  refreshes live and shows ID, plate and cédula for the selected courier; the
  Fleet Node store migrates to schema v5.
- **Business availability** - the desktop reads the server-computed `isOpen`
  flag from `businesses.list`, persists it with the cached catalog and shows
  **Abierto** / **Cerrado** on Cliente business cards, the home hero business
  slide, the Explorar **Negocios** list, the storefront banner and the product
  window. Legacy cached catalogs without `isOpen` omit the status instead of
  guessing, and local merchant businesses reflect their paused state.
- **Opt-in frame profiling** - the `profile` Cargo feature enables Rune's
  frame profiling and `RUNE_FRAME_LOG=<file>` diagnostics for release builds
  used in performance measurements.

### Changed

- **Catalog image loading and memory** - catalog media is kept encoded in
  memory and decoded lazily on first view at card (up to 512 px) or large (up
  to 1024 px) display sizes instead of decoding every cached catalog image at
  startup. Bounded LRU caches, idle-rest and memory-pressure trimming, and a
  smaller map tile cache reduce startup and home memory, GPU dedicated usage
  and CPU time substantially.

## [0.2.0] - 2026-12-26

First public source-available release (`v0.2.0`). The published
`lumon-desktop.exe` for Windows x64 is one self-contained executable with the
Fleet Node sidecar embedded and verified on extraction; the sidecar binary is
also attached for the signed updater manifest.

### Added

- **Signed GitHub Releases updater (`src/updater/`)** — interactive launches
  check the latest GitHub Release `manifest.json` + `manifest.sig` (HTTPS only;
  loopback HTTP accepted for local tests). The updater verifies the embedded
  Ed25519 public key, compares semver, downloads with progress and caps, and
  checks each artifact's SHA-256 and exact size before staging under
  `%LOCALAPPDATA%\Lumon\staging`. Verified versions activate into
  `versions/<version>/` with both `lumon-desktop.exe` and `fleet-node.exe`; a
  root launcher reads `update-state.json`, a helper relaunches after the old
  process exits, and a version that exits before confirming setup rolls back to
  the previous version on next launch. Config, SQLite databases and sessions
  stay outside the versioned install directories. Development/test overrides:
  `LUMON_UPDATE_MANIFEST_URL`, `LUMON_UPDATE_SIGNATURE_URL` and
  `LUMON_UPDATE_INSTALL_ROOT`.
- **Update experience (`src/settings.rs`, `src/transition.rs`, `src/view.rs`)**
  — **Ajustes → Actualizaciones** shows the current version, status/error,
  download progress, manual **Buscar**, **Reiniciar** when ready and a persisted
  **Actualizaciones automáticas** toggle (checks at launch and every 6 hours).
  The bottom-left prompt shows the ready version; accepting plays the 1.7 s
  glass-lens restart sequence and commits the update before quitting into the
  helper. Shell navigation, profile/theme/appearance changes and storefront
  transitions never mask; transparent fallback and Reduce Motion use an instant
  cut. Sidebar, settings and data-card versions come from `CARGO_PKG_VERSION`.
- **Release pipeline** - `.github/workflows/release.yml` builds the Fleet Node
  sidecar, embeds it into the self-contained desktop executable
  (`bundled-sidecar` feature), verifies the tag matches `Cargo.toml`, writes
  and signs the manifest with `scripts/release_manifest.mjs`, and publishes
  the desktop, sidecar, manifest and signature to the GitHub Release. The signing
  private key exists only in a GitHub Actions secret; only the Ed25519 public
  key is embedded in the app.
- **LUMON account authentication (`src/cloud.rs`, `src/auth.rs`)** — LUMON API
  email/password sign-in, registration, 6-digit email verification/resend,
  sign-out, role resolution and session bearer storage in the user config
  directory. The dialog offers **Google** (returns through the registered app
  URL scheme), **Apple** and **Passkey** (browser sign-in handoffs returned
  through a single-use ticket; no secrets or tokens in URLs). Headless/offline
  runs and tests keep the local account store:
  salted PBKDF2-HMAC-SHA-256 password digests, local `accounts.txt` /
  `session.txt`, 6-digit code and `email-outbox.txt` delivery preview. Ajustes
  includes a **Seguridad** card with **Passkeys y seguridad**: it opens browser
  passkey management when signed in with passkey-capable server support, and
  otherwise explains availability inline.
- **Account registration and password controls** — registration asks primer
  nombre, segundo nombre opcional, primer apellido, segundo apellido, correo
  con TLD delegado, contraseña de al menos 12 caracteres con confirmación,
  cédula costarricense válida, perfil, edad, términos y autorización de
  privacidad; the payload sends the composed name and name parts, cédula,
  account type and consent flags matching LUMON's contract. Password and
  confirmation fields include **Mostrar/Ocultar** reveal toggles, and the auth
  form lays out name and password pairs in two columns.
- **Five themes** — Monocromo (default monochrome dark/white), Ultramar
  (`Color`), Esmeralda, Atardecer and Violeta, each with dark and light token
  ladders. Ajustes shows five swatch cards (`theme-mono`, `theme-color`,
  `theme-emerald`, `theme-sunset`, `theme-violet`), onboarding exposes theme
  pills, the command palette cycles all styles, and persistence accepts Spanish
  aliases. Contrast tests assert accent/on-accent, text, secondary text and
  focus contrast across every theme and appearance.
- **User-entered location (`src/location.rs`, `src/cloud.rs`)** — hardcoded
  delivery zones were replaced by `State.user_location` (label + lat/lng). The
  location modal accepts an address/place and coordinates, offers **Buscar
  dirección** (Nominatim geocoding) and **Usar mi ubicación** (Windows device
  location with OS permission; denied/unavailable errors shown inline), and
  validates before applying. A saved address from a signed-in LUMON account
  seeds the location when none is chosen; Home, Explorar, storefront and
  checkout use haversine distances or show **Sin ubicación**. Business
  setup/edit configures a real address or lat/lng, previews the interactive map
  and saves the coordinate through LUMON.
- **Managed local Fleet Node and LUMON identity
  (`src/fleet_node/managed.rs`)** — **Activar Fleet Node** in Administration or
  the Panel no-service state fetches issuer metadata from LUMON API (which acts
  as the fleet identity issuer, issuing short-lived device-bound courier
  credentials and publishing the verification keys the Fleet Node checks them
  against), generates local admin token/node/agency/loopback port/database
  config, registers the node for report ingestion when signed in,
  spawns the bundled `fleet-node` sidecar, waits for health, persists
  `fleet-node.json` in the app config directory and auto-starts it on later
  launches. The managed node uses **OpenTunnel** by default; older
  loopback-only configs are migrated and the tunnel identity is pinned under
  the app folder so its public hostname stays stable. Invite links/QR codes
  carry the public origin, and the node publishes its origin to LUMON Core so
  linked couriers can rediscover it. `LUMON_FLEET_NODE_URL` +
  `LUMON_FLEET_ADMIN_TOKEN` remain developer overrides. Errors appear inline;
  no fake identity, couriers or metrics are generated.
- **Self-hosted Fleet Node workspace (`fleet/`)** — optional single-writer Rust
  service and CLI implementing the Fleet v1 protocol: strict ES256 credentials
  with DPoP binding and replay protection, one-time QR invitations, latest-only
  location ingestion, a rolling 10-minute agency trail, incidents, audit,
  scoped retention, report replication to LUMON Core, admin REST endpoints and
  a live WebSocket dashboard (snapshot/delta/heartbeat). The workspace forbids
  `unsafe` and commits no keys or secrets.
- **Courier admin Panel and roster (`src/agency.rs`)** — node-only KPIs
  (couriers, active shifts, live locations, open incidents), a courier picker,
  and a side-by-side layout with the live map and the selected courier detail
  (member status, location freshness, devices, active sessions, active shift,
  shared contact/vehicle/zone and shared metrics). Couriers join only by
  redeeming a one-time invite with an authenticated Lumon mobile session; there
  is no manual add or sample fleet in product builds. Without a node the Panel
  and Couriers views show honest **Sin servicio** / **Solo datos locales**
  states. Positions older than 120 s or disconnected are marked as last signal
  and never drawn as current.
- **Fleet map, rolling trail and profile sync (`src/agency.rs`,
  `src/fleet_node/actions.rs`)** — the selected courier's rolling 10-minute GPS
  trail is fetched from the Fleet Node on the configured map sync interval,
  drawn decimated with a distinct trail head and **Ruta 10 min** legend, and
  purged by the node (never sent to LUMON Core). Map auto-fit follows fresh
  couriers and the selected trail, with manual pan/zoom, zoom controls and
  reset/follow; stale fixes never pull the view. The operator's agency name and
  operator name publish through the fleet profile sync endpoint so mobile
  couriers see who they register with; couriers can share or withdraw their
  display name, contact, area, vehicle and optional operational metrics through
  the courier profile sync endpoint, and the desktop shows what they chose to
  share.
- **Map layers, tile cache and map settings (`src/map_tiles.rs`,
  `src/map_cache.rs`, `src/cloud.rs`, `src/settings.rs`)** — four raster
  basemaps: **Mínimo** (Esri light gray), **Oscuro** (Esri dark gray),
  **Calles** (Esri streets) and **OpenStreetMap** (standard OSM), each with
  provider attribution. Tiles are fetched one zoom above the display level for
  crisp 2x rendering, centered-out with a one-tile pan margin and bounded
  parallel workers (6 for Esri layers, 2 for OSM), using a shared HTTP client.
  A persistent disk cache under the app data `map-cache` folder (atomic writes,
  2 MB per-tile cap) restores evicted tiles and keeps recent areas available
  offline. Cached parent/child tiles cover their true bounds while exact tiles
  load; per-tile failures back off without stalling the map, and stale pan/zoom
  arrivals are dropped. The bundled Limón raster is only an offline/headless
  fallback. **Ajustes → Mapa** configures the layer, courier follow mode
  (follow live couriers or move freely), initial view (Amplia/Barrio/Cercana)
  and position refresh (5 s, 8 s, 20 s, or only with Actualizar); all map
  settings persist. Interactive pan, zoom, Ctrl+scroll zoom and click/tap point
  picking remain available for business setup.
- **Invitations, courier revocation and invite details
  (`src/agency_ops.rs`)** — Fleet Node invitations are one-time 10-minute QR or
  code invites; the created-invite card renders the real QR grid, copies the
  join link/code, shows the authenticated phone-app instructions and offers
  **Descartar token** while keeping token/QR memory-only. Invite status follows
  consume, revoke and expiry and hides the code/QR once inactive. A read-only
  detail modal shows ID, note, status, creation, expiry, consumption, linked
  courier, revocation and creator; it never recovers the token/hash. Revoking
  or deleting an invite and removing a Fleet Node courier require a confirmation
  with a reason; the node immediately revokes courier access, devices,
  sessions, the active shift and latest position while keeping the audit trail.
- **Incidents and consultation (`src/agency_ops.rs`, `fleet/`)** — Fleet Node
  incidents create/triage through acknowledge, in-progress, resolve with
  reason, dismiss and reopen transitions with honest offline/error handling;
  the local fallback keeps Open → Review → Resolved. A read-only **Consultar
  incidente** sheet shows severity, status, courier, age, description, attached
  location/accuracy and the reported/updated/resolved timeline, with available
  management actions in place and permission guards. Incident descriptions are
  never copied into audit rows.
- **Reports and LUMON order KPIs (`src/agency_ops.rs`, `fleet/`)** — Reportes
  copies fleet, incident and audit CSVs to the clipboard with every cell
  quoted, quotes doubled and formula-injection prefixes neutralized; column
  summaries match the active headers and row counts use singular/plural labels.
  CSVs contain no coordinate columns and are not written to disk. A connected
  Fleet Node separately replicates structured reports through a bounded retry
  outbox to LUMON Core: membership and shift summaries, incidents (including
  their explicit location), audit and aggregated metrics; raw GPS samples and
  the 10-minute trail never leave the node. LUMON report retention defaults to
  90 days and is configurable per node (7–365). Reportes also shows LUMON
  order/delivery KPIs attributed to active Fleet shifts for the last 30 days
  (completed, active and cancelled deliveries, offers received/accepted,
  acceptance rate, accept-to-pickup, pickup-to-delivery, average total time and
  customer rating); when LUMON is unreachable the card says so and never
  invents values.
- **Merchant operations console (`src/merchant.rs`, `src/roles.rs`,
  `src/merchant_ui.rs`)** — signed-in Negocio accounts create and own their
  business and manage a full console: Panel, Pedidos (stage tabs and advance
  actions), Productos (SKU, inventory tracking, stock, featured, availability,
  sold-out hidden from the public catalog, category manager), Promociones
  (coupon CRUD with percent/fixed/free-delivery kinds), Horario (weekly
  schedule), Ubicaciones (identity, pause/resume, real address/lat/lng and
  interactive map), Equipo (roles and active state), Analíticas (real KPIs and
  top products) and Clientes/reviews. Signed-in accounts load their real
  business, settings, staff, products, categories, promotions, weekly hours,
  reviews and order queue from LUMON API; remote images load off-thread and
  map coordinates come from the business record. Local businesses and available
  products sync into the runtime catalog so Cliente can discover and buy them
  through Home, Explorar, storefront, search, product window, cart and checkout.
- **Production catalog from the LUMON API (`src/catalog.rs`,
  `src/catalog_cache.rs`, `src/cloud.rs`)** — production builds ship no bundled
  businesses or products. Interactive sessions fetch businesses, products,
  option groups, and image URLs from the LUMON API, cache the catalog (12-hour
  TTL, 8 MiB cap) and remote media (2 MiB per image cap) under
  `%APPDATA%\lumon-desktop\catalog-cache\`, and reuse fresh cache across
  launches. Favorites, cart lines, orders, product views, and merchant records
  are remapped when the live base changes. Unit tests use synthetic
  `#[cfg(test)]` fixtures instead of real catalog data.
- **Server-side checkout (`src/cloud.rs`, `src/shop.rs`)** — signed-in checkout
  syncs the cart (`cart.clear` / `cart.addItem`), reads the server quote and
  payment methods, shows the real SINPE recipient, accepts a user-selected
  receipt image (PNG/JPG/WebP up to 5 MB), uploads it as checkout proof, and
  places the order with `orders.place` and a client request id. Local/offline
  checkout stays available when the server path is unavailable.
- **Marketplace discovery v0.2 (`src/home.rs`, `src/explore.rs`,
  `src/storefront.rs`, `src/index.rs`, `src/palette.rs`)** — Home leads with
  search and location, a compact three-slide hero, category rail, bounded
  product grid, distance-sorted businesses, **Para ti** picks, **Vuelve a
  pedir**, **Vistos recientemente** (session-local, max 8) and **Ver todos**
  hand-offs. Explorar has a collapsible filter column (hierarchical categories,
  searchable distance-sorted businesses, price and distance bands, sort,
  Favoritos), active-filter chips and incremental **Cargar más** pagination.
  Storefronts have an identity banner with real metadata, in-store search,
  category chips, adaptive product grid, load more and a back control. The
  command palette records recent searches (max 6, newest first), offers a **Ver
  resultados en Explorar** hand-off, and the shared `OnceLock` index provides
  accent-folded multi-token search, category and business lists and distances
  to the user-entered location. The temporary customer↔courier chat collapses
  to a titlebar **Mostrar chat** capsule and focus hands off both ways.
- **Shared Quiet Interface primitives (`src/ui.rs`, `src/marketplace_ui.rs`)**
  — quiet section headers/count captions, focus helpers, quiet actions, empty
  blocks, disclosure rows, buttons and shared product/business cards reused by
  Home, Explorar, Storefront, Favoritos and operations consoles.

### Changed

- **Quiet Interface UI polish** — the Cliente Home is search/location first,
  with a quieter hero, clean section headings without accent bars or count
  capsules, decluttered product cards (no repeated `Envío ₡0` or options
  overlays), single-metadata business cards, a quieter Favoritos empty state
  and calmer sort pills. Explorar and Storefront share one product card and
  storefront layout, drop the duplicate result footer, use auto-fill grids and
  show active filter chips only when the filter column is collapsed. Commerce,
  tracking, chat, notifications, auth, location, onboarding and palette copy
  and surfaces are tighter, with duplicate confirmation/tracking status copy
  and the chat info banner removed while honest labels, keys and disabled states
  remain. Ajustes, auth and the operations consoles keep permission guards,
  denied states, retention and invite/QR safety while removing duplicate
  headings, eyebrows and long helper text. The shell uses unified 30 px
  titlebar controls with 10 px radius, 16 px popovers, a stronger active
  navigation state and focus rings across sidebar, profile, titlebar, dialog
  and form controls; selected controls use `accent_soft` + `accent_text` +
  hairline. Theme swatches keep full labels and keep the selected check inside
  its card.
- **Theme system** — the Color/Ultramar palette was refined to a deeper
  ink-navy dark ladder with stronger borders and a crisp cool light canvas;
  Monocromo remains the default. Dark/light focus and accent steps were tuned
  so all five themes pass the contrast checks for buttons, body, captions and
  focus rings.
- **User-entered location and distances** — removed the hardcoded Centro de
  Limón, Limoncito and Barrio Quinto zones from UI and query paths; legacy
  `zone=` preferences are ignored. Home, Explorar, storefront and checkout
  compute haversine distances from the user's entered point (or show **Sin
  ubicación**), the location pill shows the chosen label or **Elegir
  ubicación**, checkout shows the location row, and the catalog index no longer
  caches per-zone distance orders.
- **Courier admin Panel and Administración redesign** — the Panel puts the live
  map and selected courier detail side by side under four KPIs, with a
  status/connection badge, agency rename, courier picker, refresh control, map
  legend and honest loading/offline/error/empty states. Administración is
  reduced to disclosure-based sections: service activation and connection check
  with expandable technical details and diagnostics; privacy and data cleanup
  with persisted toggle switches for retention datasets and an expandable scope
  picker; recent activity with a **Ver toda la actividad** windowed audit list
  (recent three shown first, virtualized rows once expanded, paged past the
  first 200 node events); and **Más opciones** with a session-only local role
  preview and wrapped permission matrix. Role preview is a view-only check, not
  multi-user auth, and every action guard still lives in Rust. Toggles, cleanup,
  audit reasons and scoped manual purge record local/node audit events and keep
  confirmations open with a persistent error until the node answers.
- **Fleet persistence and lifecycle** — local preferences persist theme,
  appearance, motion, map layer/detail/follow/sync, user location, sort,
  favorites, onboarding, auto-update, local merchant data and local Fleet
  console records (invites, incidents, audit, retention policy, manual
  retention scope toggles and diagnostics) with sanitization, id sequences and
  caps (64 invites, 128 incidents, 256 audit events; retention clamped
  7–365 days). The one-click managed node keeps its generated
  `fleet-node.json` (admin token and tenant ids) in the user config directory
  outside the repository and prefs; env-supplied remote tokens, invite tokens
  and QR payloads stay in memory and are never persisted or logged. Fleet Node
  state, role preview, drafts, open modals and update progress remain
  session-only. Legacy manual courier/sample preferences are ignored on load;
  profile switches, sign-in, sign-out and **Borrar datos de sesión** reset the
  role preview, close Fleet modals, clear invite secrets and update session
  dirty flags.
- **Settings and session safety (`src/settings.rs`, `src/auth.rs`)** — Ajustes
  adds the **Mapa** card (layer, courier follow, initial view, refresh cadence
  and **Tu ubicación** row) and the **Seguridad** card with **Passkeys y
  seguridad**; **Restablecer preferencias** and **Borrar datos de sesión** now
  open confirmation dialogs with irreversible-action copy, focus on Cancelar
  and Escape/outside-click dismissal. **Restablecer filtros**, **Limpiar
  carrito**, **Restablecer preferencias** and **Borrar datos de sesión** disable
  when they are no-ops. Auth fields clear reveals and password inputs on
  screen changes, sign-in/registration/verification resets and sign-out.
- **Merchant console visual refresh and remote data** — Negocio uses the shared
  merchant UI system: 22 px page rhythm, tonal cards, one page header per
  screen, quieter section bars, a `STAT` KPI grid, semantic chips, 44/38/34 px
  buttons, 42 px fields and hairline dividers, with accent limited to primary
  actions, selection and focus. The Panel, Pedidos, Productos, Promociones,
  Clientes, Horario, Ubicaciones, Equipo, Analíticas and Ajustes screens share
  consistent cards, modals and honest empty states, and signed-in accounts
  render real API data and images when available, falling back to local data
  only for headless/offline mode.
- **Windows-first supported path** — the signed release/update path targets
  Windows x64 (`lumon-desktop.exe` + `fleet-node.exe`), Google return uses the
  registered Windows URL scheme, device location uses the Windows geolocation
  permission flow, and the app icon is embedded through the Windows resource.

### Fixed

- **Checkout delivery and service fees (`src/shop.rs`, `src/tracking.rs`)** —
  local/offline delivery now charges the flat `₡1.500` fee instead of falsely
  claiming free delivery, and every order charges the fixed `₡150` LUMON
  platform service fee. Review, confirmation and tracking show `Subtotal`,
  `Envío`, `Servicio de plataforma` and `Total`; local orders store both `fee`
  and `service_fee`, pickup shows `—` for delivery while still charging the
  service fee. Online mobile/API checkout continues to use the business/road
  delivery quote plus the platform fee.
- **Auth Enter key (`src/auth.rs`)** — pressing Enter in any auth field called
  the local-store submit instead of the LUMON-aware submit, so the first
  attempt against a remote account failed before the button was clicked. All
  auth fields now submit through the active path (LUMON API when enabled, local
  fallback otherwise).
- **Fleet Node hardening** — slow REST refreshes no longer overwrite newer
  WebSocket state; audit fetching pages past the first 200 rows; late invite
  tokens are dropped if session data is cleared while creation is in flight;
  created-invite status follows consume/revoke/expiry and hides code/QR once
  inactive; the pairing code is shown ungrouped for manual entry; fleet config
  and secret-bearing debug output are redacted; selected pills use
  `accent_soft` + `accent_text` + hairline; idle invite expiry schedules a
  bounded redraw; audit reason validation/truncation share one limit; role
  preview resets on profile/session boundaries.
- **Map and location reliability** — exact tiles fall back to cached
  parent/child tiles while loading, stale pan/zoom results are discarded,
  per-tile retry backoff stops one failed tile from stalling the viewport,
  disk-cached tiles restore after memory eviction, and the bundled raster is
  only used for headless/offline builds. The location modal validates label and
  coordinates, reports geocoding/device-permission failures inline, and no
  longer offers preset zones.

### Security

- **Signed updates fail closed** — the manifest signature is verified with the
  embedded Ed25519 public key before any download; every artifact is checked
  for SHA-256 and exact size; production URLs must be HTTPS; the signing private
  key lives only in CI and the release workflow fails when it is missing. A
  version that does not confirm setup is rolled back on next launch.
- **Fleet Node access and credentials** — courier credentials require ES256
  verification, exact issuer/audience/tenant checks, DPoP key binding, replay
  protection and required scopes; admin REST and WebSocket calls require the
  admin bearer token (never in a URL, constant-time compared); invite tokens
  are stored only as hashes and shown once in memory; raw GPS history beyond
  ten minutes is never kept; retention is scoped, audited and guarded; incident
  descriptions/coordinates are excluded from audit rows; report replication
  only sends structured reports/metrics and never the GPS trail.
- **Accounts and sessions** — passwords use salted PBKDF2-HMAC-SHA-256 and are
  never stored in clear; bearer sessions live outside the repository in the
  user config directory (or memory for env-supplied node tokens); Google, Apple
  and passkey handoffs use single-use attempt-bound tickets with no secrets or
  tokens in URLs; invite QR/token payloads are never logged.
- **CSV export** — every cell is quoted, quotes are doubled and formula
  prefixes (`=`, `+`, `-`, `@`, tab, CR) after leading Unicode whitespace are
  neutralized before copying to the clipboard; no CSV is written to disk or
  includes coordinates.

### Docs

- **Documentation** — `DESIGN.md`, the mirrored design skill, `AGENTS.md`,
  `CLAUDE.md` and `README.md` describe the Quiet Interface, five themes,
  user-entered location, signed updater, one-click Fleet Node with OpenTunnel
  default, invite-only couriers, rolling 10-minute trail, LUMON Core reporting,
  map layers/settings, retention toggles and the source-available licensing
  model.
- **Source-available licensing and asset credits** — LUMON Desktop is
  documented as source-available (MIT `LICENSE` plus the restriction in
  `NOTICE.md`), not OSI-approved. Legacy catalog photos, `assets/media/*`, and
  the legacy catalog generator were removed from the current tree;
  `landing-hero.webp` is original procedural artwork. The LUMON B3 Beacon mark
  and app icons remain excluded from public credits until their provenance and
  trademark status are confirmed.
- **Verification** — the root desktop test suite passes with `cargo test`
  (live-network tests are ignored) and the Fleet workspace passes with
  `cargo test --manifest-path fleet/Cargo.toml`.

### Removed

- **Hardcoded location presets** — Centro de Limón, Limoncito and Barrio Quinto
  removed from the location UI and query paths; legacy `zone=` preferences are
  ignored.
- **Legacy courier/Fleet shortcuts** — manual add-courier, sample fleet actions
  and the local pre-invitation form were removed from product builds; legacy
  manual courier and sample fleet preferences are ignored on load, and no fake
  couriers, positions or metrics are shown.
- **False free-delivery UI** — removed the `Envío ₡0` promo badge helper and
  free-delivery copy; local delivery now shows the real fee.
- **Chat info banner** — the temporary chat no longer renders the info banner.

## [0.1.0] - 2026-12-21

Initial development snapshot of the LUMON neighborhood marketplace, built in
Rust with the Rune UI framework (no webview, no JavaScript). This snapshot was
not published as a tagged public release.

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

