---
name: lumon-desktop-design
description: Design and review LUMON Desktop UI with the project's Quiet Interface visual direction, warm matte editorial food-marketplace styling, seven themes (Carbón default, Crema, Matcha, Terracota, Café, Cobalto, Gris), eight user-selectable accents, token system, card anatomy, map layers, and 60 fps ambient + display-refresh Rune micro-interactions. Use before changing any screen, component, spacing, colour, typography, or motion.
---

# LUMON Desktop — design direction

LUMON Desktop is a native **source-available** commercial + operational desktop
app (MIT `LICENSE` + `NOTICE.md` restriction; not OSI-approved open source —
never call it open source). Every screen must be useful for running a real
neighborhood marketplace and beautiful enough to screenshot.

## Quiet Interface (canonical)

Vercel/opencode-inspired discipline, LUMON identity: one page title + one section title + item title + CAPTION metadata. No decorative eyebrows, accent bars, duplicate subtitles or count capsules. One accent action per region. **Selection sources:** category/sort/favorite quick chips use solid warm cream in dark (charcoal in light) with canvas ink via `marketplace_ui::chip_row`; filter rows, choice pills and other controls use `accent_soft` + `accent_text` + 1 px `accent_border` hairline, never filled accent or accent-only border; hover is colour only. Empty state = title + one short line + at most one action. Geometry: panels 22, dialogs 26, popovers 20, cards 18, controls 12 (`ui.rs` constants); buttons 44/40/32, inputs 40. Two surfaces max; `panel_border` outside, `divider` inside. Opaque `on_accent` on accent fills; hierarchy from size/weight, not alpha. Surfaces are warm matte and opaque; accent is user-selectable (default Terracota) and there are no coloured accent glow shadows on buttons, cart badge, toggles, selected chips, theme swatches or panels. Reuse `ui.rs`, `marketplace_ui.rs`, `merchant_ui.rs` instead of new one-off factories; keep all keys, honest states and reduced-motion cuts. Scroll containers (Home `home-scroll`, Explore results, Storefront, Favorites, Settings, merchant pages, product window, cart/fulfillment/payment/review/done, orders, tracking) keep 32 px bottom padding so bottom rows/prices are never cut off. Explore mounts one opaque panel view per navigation (no ghosting).

Use shared button, disclosure and focus primitives. Check normal, hover and
pressed label contrast across all themes. Rails move only on user input.
Use virtual grids with stable product keys for Explore and storefronts. Keep
destructive resets behind explicit confirmation (focus starts on Cancelar,
Escape/outside cancels) and chat specific to delivery. Password fields offer a
labelled Mostrar/Ocultar reveal. Verify collapsed groups, keyboard navigation
and 960×600 layouts with Rune `Runtime` tests. Named scenes/fixtures are
`#[cfg(test)]` only; the legacy perf script needs a catalog fixture or live
cached catalog.

## Visual identity

- **Seven matte themes**, defaulting to the Terracota accent (user-selectable):
  **Carbón** (`Mono`, default; warm charcoal `#121110`, surface `#1B1918`,
  hover/active `#262321`, cream ink `#F5F2EB`; light paper `#F7F5F0` / `#FFFFFF`),
  **Crema** (`Color`), **Matcha** (`Emerald`), **Terracota** (`Sunset`),
  **Café** (`Violet`), **Cobalto** (`Cobalt`, deep matte cobalt blue) and
  **Gris** (`Gray`, neutral white/black/gray surfaces and ink, no warm tint).
  Keys `theme-mono|color|emerald|sunset|violet|cobalt|gray`; `ThemeStyle::ALL` order and
  `next()` cycle run Mono -> Color -> Emerald -> Sunset -> Violet -> Cobalt ->
  Gray -> Mono; aliases `carbon`, `crema`, `matcha`, `oliva`, `terracota`, `cafe`,
  `cobalt`/`cobalto`/`azul`/`ultramar`, `gris`/`gray`/`neutral`/`blanco`/`negro`
  are accepted in palette/env/persistence. Default accent
  Terracota: dark `#CC4A12` hover `#C7440D` press `#B83B09`; light `#C2410C`
  hover `#A8360A` press `#8F2D07`; `on_accent` white. Semantic soft tokens use
  10% alpha; warning amber, success sage/olive, danger warm red, info warm blue.
  Secondary text `#B8AFA4` dark / `#645B53` light. Palettes in `src/theme.rs`
  are OKLCH-anchored with warm tinted neutral ladders; `theme::contrast_tests`
  enforces AA text/status (>=4.5:1) and non-text (>=3:1) contrast across all
  surfaces, soft tints, hover/pressed states and both appearances (thresholds
  unchanged).
- **Accent customization:** `theme::AccentStyle` provides eight curated accents,
  all validated by
  `theme::contrast_tests::every_accent_meets_contrast_across_themes_and_appearances`
  across seven themes × dark/light: **Terracota** (default; `terracota`; dark
  `#CC4A12` / light `#C2410C`, white ink), **Cobre** (`cobre`; `#B06131` /
  `#A65324`, white ink), **Cayena** (`cayena`; `#CE443A` / `#B3261E`, white
  ink), **Azafrán** (`azafran`; dark `#E0A12E` with ink `#241503` / light
  `#855600`, white ink), **Oliva** (`oliva`; dark `#7E9B4E` with ink `#12170A` /
  light `#4F6B2A`, white ink), **Vino** (`vino`; `#C0486C` / `#8F2947`,
  white ink), **Cobalto** (`cobalto`; `#3B6EEA` / `#2557C7`, white ink;
  cobalt blue) and **Gris** (`gris`; dark `#DCDCDC` with `#111111` ink / light
  `#171717` with white ink). Each supplies accent, hover, press, accent_text, accent_soft/wash
  (16%/9% dark, 12%/8% light), accent_border, accent_indicator, on_accent and
  focus. `theme::tokens(dark, style)` stays the default Terracota palette (Gray
  uses neutral ink + Gray base accent);
  `theme::tokens_with_accent(dark, style, accent)` drives `view::view`;
  `theme::accent_swatch(dark, accent)` feeds pickers. `State.accent` defaults
  Terracota; `State::set_accent` updates buttons, indicators, cart count,
  badges, focus and theme preview instantly. Persistence uses `accent=<key>`
  (`AccentStyle::key()`/`from_key()` with aliases incl. `gris`/`gray`/`neutral`/
  `blanco`/`negro`); palette offers `Usar acento <label>` actions with keywords.
  Ajustes → Preferencias uses a compact "Color de acento" dropdown button
  (`settings-accent-dropdown`) inside Estilo opening the anchored
  `accent-dropdown-menu` (option keys
  `accent-terracota|cobre|cayena|azafran|oliva|vino|cobalto|gris`) with a
  transparent outside-click dismiss layer; no inline accent swatches/grids.
  "Restablecer tema" and Preferences reset restore Terracota.
- **Typography**: Space Grotesk (bundled variable sans, 300-700) is the default
  UI family for a warm editorial voice; OpenMono and Inter remain bundled and
  selectable in Ajustes → Preferencias → Fuente (persisted `font_family`).
  Radii are generous: cards 18, popovers 20, panels 22, dialogs 26, controls 12
  (`CARD_RADIUS=18`, `POPOVER_RADIUS=20`, `DIALOG_RADIUS=26`,
  `CONTROL_RADIUS=12`, sidebar/panel `PANEL_RADIUS=22`); shadows are warm-black
  soft ambient `theme::shadow(t)` (dark alpha 0.44 / light 0.12).
- **Additional themes**: Crema, Matcha, Terracota and Café are warm companion
  palettes; Cobalto adds a deep matte cobalt-blue option and Gris adds a neutral
  white/black/gray option alongside them (never replacing the warm set). All
  seven exist in dark and light appearance (Sistema / Claro / Oscuro). Carbón
  is the default; all seven are visible as radios in onboarding (Ajustes uses
  the Tema dropdown), and the command palette offers direct named theme +
  appearance + accent actions.
- **Warm matte materials:** metallic/gamer effects are gone from visible UI.
  Two Rune `ElementShader`s are active/prewarmed (`rune_fx::shader_specs()`
  returns 2 specs): `aurora`, used at reduced warm intensity for landing,
  onboarding, settings preview, hero and app ambience, and `liquid_glass`
  (`src/fx/liquid_glass.wgsl`), used only by the floating address box on the
  location gate's full map (warm theme-tinted liquid ripples/sheen/rim, never
  chrome/metal, still glossy pose under Reduce Motion).
  `metal_frame`, `holo_text` and `plastic` are passthroughs returning the
  element unchanged; `liquid_metal` orb/spec code is removed; `brand_orb` (name
  kept for callers) is a flat theme-tinted BEACON SVG icon only (no circle,
  shader, shadow or animation). Existing
  `src/fx/{liquid_metal,metal_ring,holo_text,plastic}.wgsl` are unused and not
  compiled in. Surfaces are matte/opaque: sidebar transparent over canvas/root
  aurora (same tone as the surrounding shell, no fill/right divider); workspace
  `panel_shell` uses the subtly differentiated opaque `workspace` surface
  (`canvas.mix(panel, 0.55)`) with 1 px `panel_border` hairline, 22 px radius and
  soft ambient shadow; product cards opaque `panel`; settings cards, theme swatches,
  preview and pills flat opaque `panel`/`control` with hairlines and no shadow
  (crisp, nothing clipped by the settings scroll), search 48 px flat matte
  panel fill with hairline and no shadow, offer cards 108 px and pick
  cards 104 px opaque `panel`. `BackdropBlur` remains only on modal scrims
  (sigma 10), the theme-preview/lab glass tile while `experimental_glass` is
  on, and the location-gate floating address box over the full map; never blur
  repeated cards/rails/controls/search/popovers/toasts/settings cards. No coloured accent glow shadows on buttons, cart badge, toggles,
  selected chips, theme swatches or panels; titlebar Comandos/Avisos/Carrito
  capsules are flat opaque `control` + `panel_border` hairline (no shadow), the
  Ctrl K keycap is flat and the command palette top line is a flat 1 px
  hairline (no accent glow). No metallic gloss/rims/chrome/lettering,
  neon/fire/plasma/electric/CRT or gradient text outside the listed brand
  surfaces; full `rune-fx`/`rune-light` remain proposed, not shipped. Ajustes →
  Experimental toggles four layers at the source (defaults ON; keys
  `settings-exp-*` / `experimental_*` preserved; labels "Campo aurora Rune",
  "Cristal y desenfoque", "Cristal cálido", "Contraste editorial"; lab tiles
  "Aurora", "Cristal", "Cálido" / "Marca plana", "Wow" / "Sombra cálida").
  Desarrollador hosts the persisted developer HUD (default OFF; active layers
  "Aurora · Cristal · Cálido · Contraste", where `experimental_wow` shows as
  "Contraste"), theme row, live fps, "Ritmo de cuadros" `60 fps · 120 Hz · 15 Hz`
  and live token strip. Debug-only `LUMON_DEV_*` overrides are ignored in
  release builds.
- Accent (default Terracota, user-selectable) is reserved for: primary CTA,
  selected navigation/category/tab, active step, focus ring, badges that mean
  action, interactive highlights and the documented map-marker exception. Never
  use accent as decoration or for large backgrounds.
- Radii: cards 18, popovers 20, panels 22, dialogs 26, controls 12, chips pill.
  Spacing rhythm: 4/8/10/12/14/18/22.

## Layout architecture

1. Borderless 40px titlebar: sidebar toggle left; “Comandos” command capsule,
   notifications bell and cart (Cliente) before native window controls right;
   drag region; no divider. Comandos/Avisos/Carrito capsules are flat opaque
   `control` fill + `panel_border` hairline (no shadow); Ctrl K keycap is flat.
2. **Fixed sidebar composition** (~20% width, clamp 220-320): brand slot (flat
   theme-tinted BEACON SVG + wordmark + current theme label: "Desktop · {theme}"),
   diverging hairline, nav pills with 26 px icon tiles, profile chip bottom-left
   and dynamic version line ("Hecho para Limón y el mundo", from
   `updater::current_version()`, currently 0.5.1) stay in the same order and
   positions - only finish changes. Sidebar is transparent over the root
   canvas/aurora (same tone as the rest of the shell; no fill, no right
   divider). Active pill is `control_strong` + 3 px `accent_indicator` rail at
   the left edge (default Terracota); active badge and status dot use the
   selected accent; avatar disc is neutral; brand mark is flat (no liquid-metal
   orb). Do not reorder or add chrome.
3. Workspace panels: `panel_shell` uses the subtly differentiated opaque
   `t.workspace` surface (`canvas.mix(panel, 0.55)`) with a 1 px `panel_border`
   hairline and soft ambient shadow, radius 22; two floating panels when
   the temporary customer↔courier chat is open with an active order; otherwise
   one full panel; gap 10 reveals canvas.
4. Overlays are centered dialogs on `t.scrim`, radius 26 (canonical
   `DIALOG_RADIUS`), hairline border: product 780×540, checkout 640×560,
   location 660×≤680, tracking 640×600, onboarding 660×520, command palette
   640×520. Click inside never dismisses; only outside click, X, or Escape.
5. Search (`marketplace_ui::catalog_search`) is a 48 px flat matte `panel`
   capsule with 1 px hairline and no shadow: leading SEARCH icon, input,
   optional clear X, `/` keycap and sliders filter button on the right. Enter
   submits; the filter button opens Explorar with filters visible.

## Profiles — never mix

- **Cliente**: Inicio, Explorar, Pedidos, Favoritos, Ajustes.
- **Courier admin**: Panel, Couriers, Entregas, Invitaciones, Incidentes,
  Reportes, Administración, Ajustes.
- **Negocio**: Panel, Pedidos, Productos, Promociones, Clientes, Horario,
  Ubicaciones, Equipo, Analíticas, Ajustes.
Each profile has its own home and content. Role-specific data only.

## Card anatomy

- **Product card** (`marketplace_ui.rs`, shared by Home/Explore/Storefront/
  Favorites; `PRODUCT_CARD_W=212`, `PRODUCT_CARD_H=238`, `PRODUCT_PHOTO_H=132`):
  opaque `t.panel` surface, radius 18, hairline + ambient shadow. Photo inset
  6 px with 10 px inner radius (138→132 px high) and subtle warm top/bottom
  scrims; 32 px glass-circle heart top-right (selected accent fill when saved)
  and 32 px quick-add/options circle bottom-right on the photo (selected accent
  `+` with `on_accent` ink for direct add; translucent dark sliders circle for
  products with options). Meta below has no hard top border: name 14/600 clamp 2
  lines, real business · category caption, price PRICE bottom-left, `accent_text`
  options label ("N opciones ›") bottom-right or chevron when no options. Hover accent border
  / `panel_alt`; fixed height keeps price and options fully visible in the
  initial 1280×800 Home view, and Explore/Storefront virtual grids use the
  shared `PRODUCT_CARD_H`. No promo badge or price on the photo; no hard top
  border on the meta.
- **Category/sort/favorite quick chips**: selected uses solid warm cream in
  dark (charcoal in light) with `canvas` ink via `marketplace_ui::chip_row`;
  idle uses warm panel tones; never filled accent. Filter rows, choice pills
  and other controls keep `accent_soft` + `accent_text` + `accent_border`
  selection.
- **Business card** (252 wide): opaque `panel`, radius 18, photo inset 6 px
  with 10 px inner radius and subtle warm scrims, translucent distance pill
  top-left, availability pill (success hairline when open), name, star rating,
  category · prep · distance, address caption, ambient shadow, hover accent
  border; click opens the storefront.
- **Storefront banner** (176 px): business photo with a warm-black scrim (no
  blur), 30 px back capsule, name in `on_accent` ink and sentence-case
  metadata; no second accent fill.
- **Horizontal strips** (categories, businesses, offers, picks, recent,
  reorder, storefront categories, active filters): bounded shelf with fade
  edges; wheel/trackpad vertical gestures translate to horizontal scroll,
  mouse drag works, and section headers carry round 30 px prev/next buttons
  (`ui::rail_nav`, keys `…-nav-prev` / `…-nav-next`, labels "Desplazar a la
  izquierda/derecha"). Never rely on a hidden scrollbar.
- **Offers and Picks "Para ti"**: offer cards 296×108 and pick cards 250×104,
  both opaque `panel` with 14/16 radius; picks show real history only; without
  history the heading is "Descubre productos" / "Del catálogo completo."
- **Primary button**: h 44 (dialog/forms) or 40 (compact), radius 12, selected
  accent fill (default Terracota), on_accent 14/600, warm ambient shadow only
  (no gloss/halo/accent glow). **Secondary**: control fill + hairline border.
  **Option pill**: h 32, radius 16, selected `accent_soft` + `accent_text`.
- **Map home (Cliente Inicio default):** full-bleed tile map panel (`home-map`,
  radius 22, no padding) centered on the saved user location (`location=`
  persisted; session pan/zoom, default zoom 13). Business markers are accent
  fill + `panel` rim (`business_marker_style`, 30 px, selected 38 px) at each
  shop's exact registered `lat`/`lng` (never a placeholder point; keys
  `home-map-marker-{idx}`); saved
  location pin 22 px `panel` + 2 px accent border + 8 px accent core
  (`home-map-user-pin`); bottom-left attribution; bottom-right legend (compact
  swatches under 660 px); round zoom buttons (`home-map-zoom-in`/`-out`);
  recenter (`home-map-locate`); top-right location pill (`home-map-location`).
  Floating minimal card (`home-map-card`, left 16 / top 70, w 292..360,
  h 220..520, radius 20, opaque `panel`, hairline, ambient shadow): list of
  located businesses sorted by distance (`home-map-businesses`, 60 px rows
  `home-map-business-{idx}` with 42 px thumb/name/meta/chevron; `home-map-fit`
  "Ver todos" when no marker is visible in the uncovered map);
  `home-map-card-toggle` (28 px round Minus in list/detail headers) minimizes
  the card to a compact 40 px `Negocios · N` pill at left 16/top 70 and reopens
  it; clicking a row
  or marker swaps inside the card to that business's products
  (`home-map-detail`, `home-map-products`, 56 px rows `home-map-product-{idx}`
  open the product window, back `home-map-card-back`, never a storefront
  takeover, `Transition::none()` so no ghosting). Top-left `home-view-toggle`
  segmented Mapa/Catálogo (`home-view-map`, `home-view-catalog`, active
  `accent_soft` + `accent_text` + hairline); the catalog feed keeps
  `home-scroll` and a compact top-row Mapa button (`home-view-map`). Both card
  scrollers keep 32 px bottom padding.
- **Hero**: Home featured banner wide 192 px (compact 144 px), 50/50 split copy
  left / photo right preserved, no contours/glints/divider/metal rim; reduced
  warm aurora under panel veil; amber dot + "SELECCIÓN DEL BARRIO" eyebrow;
  DISPLAY 38/40 headline; primary accent CTA "Ver producto →" (default
  Terracota) with `on_accent` ink; secondary warm "Explorar" control; price
  chip is a subtle translucent pill (`canvas` 62% + hairline) bottom-left over
  the photo; glass-style circular prev/next arrows, counter and dots with
  accent active dot. With chat open omit the photo and use 22 px title.
- **Fees**: delivery ₡1.500 + fixed platform service fee ₡150; pickup has no
  delivery fee and uses “Listo para retirar”/“Retirado”. Card payment is
  disabled with “Próximamente”. Local checkout discloses no real payment.

## Map surfaces

- Four layers: **Mínimo** (default, Esri light gray), **Oscuro** (Esri dark
  gray), **Calles** (Esri street), **OpenStreetMap** (OSM Standard). Esri max
  logical zoom 15; OSM 18. Each shows its own attribution (Esri credit line +
  "© OpenStreetMap contributors", or "© OpenStreetMap contributors") in the map
  caption and Ajustes → Datos.
- Location is user-entered (label + lat/lng, Nominatim, Windows Geolocator);
  the location modal map is interactive for every role (drag pan, wheel / +/-
  zoom, click pick with placeholder + optional reverse geocode); the Cliente
  Inicio map home is interactive too (drag pan, wheel / +/- zoom 9..layer max,
  clickable business markers and card) and centered on the saved user location;
  no hardcoded zone presets, zone pills, pulsing zone rings or map shimmer.
- **Location gate (signed-in, no saved location):** launch shows the branded
  landing; a restored session auto-enters after 1.15 s. The gate shows first
  only a centered address input on the plain canvas (no LUMON/art); Enter or
  `Buscar` transitions (opacity + subtle scale) to a full-window interactive
  map with a 58 px floating glossy liquid-glass address box (`BackdropBlur` +
  `rune_fx::liquid_glass_surface`, radius 22, zoom bottom-right, attribution
  bottom-left, accent pin + result row). Enter in the focused box or `Usar`
  confirms a resolved address (`LocationDraft::resolved_label`); map click
  autosaves; both enter the app and persist the location. Saved locations skip
  the gate. Keys: `location-setup`, `location-setup-input`,
  `location-setup-search`, `location-setup-open-map`,
  `location-setup-fullmap`, `location-setup-map-box`, `location-setup-glass`,
  `location-setup-map-input`, `location-setup-result`,
  `location-setup-confirm`, `location-setup-map-hint`.
- Tiles fetch one zoom above logical zoom for 2× sharpness, center-out on a
  bounded parallel pool (6 Esri / 2 OSM), cached on disk (layer key + numeric
  z/x/y), with cached parent/child fallback while loading. The bundled Limón
  raster is offline/headless fallback only.
- Negocio maps drag live, +/− and Ctrl+scroll zoom (11..layer max), click picks
  lat/lng; modal maps outside Negocio use the same drag plus plain-wheel zoom
  and click pick. Fleet map auto-fits or manual 9..17; selected courier shows a
  rolling 10-minute decimated trail (≤120 inert dots, head accent 95%).
- **Pin marker exception**: markers are the only accent-filled non-CTA
  elements via one shared descriptor + legend (`node_marker`): live 24 text,
  selected 28 accent, ghost 22 panel_alt + text_secondary border, trail 6 accent
  55%, head 9 accent 95%; legend counts + “Ruta 10 min”. Stale GPS (>120 s) is
  "Sin señal" with timestamp, never live.

## Typography (Space Grotesk via Rune)

DISPLAY 38/700 lh40 tracking -1.1 · PRODUCT_TITLE 22/700 lh27 · SECTION_TITLE
17/600 lh24 · PANEL_TITLE 15/600 · CARD_TITLE 14/600 · PRICE 15/700 ·
PRICE_LG 20/700 · BODY 14/400 lh21 · NAV_LABEL 14/500 · TAB_LABEL 13/500 ·
CHIP_TITLE 13/500 · CHIP_SUB 11.5/500 · CAPTION 12/500 · EYEBROW 11/700
tracking +1.3 (uppercase, limited to existing overlines).

## Motion — 60 fps ambient, display-refresh interaction

- `interactive(e)` = `motion::SNAPPY` + press curve 50/90 ms ease-out.
  No delayed hover tweens, no press_scale on wide rows/list items.
- Hover colour changes only; never layout springs on product/category grids.
- Hero: reduced warm Rune aurora wash under a panel veil (`hero-aurora`, still
  or slow drift); **no contours/glints/divider/metal rim, no conic sheen, no
  colored glow**.
- Onboarding: 126 px header band has reduced warm Rune aurora (`onb-aurora`)
  + accent wash with vector contours, clipped and inert, with **no radial glow
  or conic sheen**. Landing pointer motion uses only safe `Live` layers: aurora
  pointer uniform, per-icon far/mid `live_offset`, and one composed coconut
  world pan/tilt (never full-window atmosphere/glow transforms or nested art
  transforms, which caused GPU tile cuts); glow loops honor Reduce Motion and
  the wordmark has no text shadow;
  the selected live Fleet marker halo and unread badge pulse; all settle under
  Reduce Motion.
- Skeleton shimmer for photos still decoding (`LoopSpec::slide` sweep).
- Modals: `Transition::opacity()` with 0.14–0.18 s ease-out.
- Toasts: 2.8 s, `tx.wake_after`, success/info/danger edge.
- Update transition: one-shot 1.7 s prismatic refraction wave only when the
  user accepts a verified update; Reduce Motion and CPU fallback cut instantly.
- Reduced motion is honoured by Rune; never depend on animation to convey state.
  Shader clocks are only attached when animated and not under Reduce Motion;
  aurora ribbons and landing ambience hold still.
- Frame pacing targets 60 fps ambient (`AMBIENT_FPS=60.0`) and 15 Hz unfocused
  (`UNFOCUSED_FPS=15.0`); Rune steered pacing keeps scrolling, navigation and
  direct interaction at display refresh rate (120 Hz on 120 Hz panels, 60 Hz on
  60 Hz panels). Only the `aurora` and location-gate `liquid_glass` shaders are
  prewarmed/active; legacy metal/holo/plastic shaders are unused passthroughs.
  Performance budget: `BackdropBlur` only on modal scrims (sigma 10), the
  location-gate floating address box, and the theme-preview/lab glass tile
  while `experimental_glass` is on; no blur on repeated cards/hearts/
  badges/chips/hero controls/popovers/toasts/settings cards. Use the developer
  HUD (`diagnostics::live_fps`) to verify live drawn fps.

## Settings, onboarding and Fleet facts

- **Ajustes order**: page has a 252 px inner nav (icon tiles, active pill,
  flat opaque cards (hairline only, no drop shadow), header summary chip) and
  scrolls with 32 px bottom padding.
  The right content fills the remaining width (no 820 px cap; header, group and
  cards reach the trailing 28 px padding); page pt/pb 12, setting rows py 9,
  blocks py 8; flat cards/preview/pills have hairlines and NO drop
  shadow (crisp edges, nothing clipped by the scroll viewport).
  Tema card: Estilo block (`theme-style-row`) with two compact dropdown rows
  instead of inline swatch grids: `settings-theme-dropdown` (dark/light mini
  swatch pair + current theme + chevron) opening the window-root anchored
  `theme-dropdown-menu` (`theme-mono`, `theme-color`, `theme-emerald`,
  `theme-sunset`, `theme-violet`, `theme-cobalt`, `theme-gray`; labels **Carbón,
  Crema, Matcha, Terracota, Café, Cobalto, Gris**; 42 px rows with swatch,
  label, description, check), and `settings-accent-dropdown` (18 px dot +
  current accent + chevron) opening `accent-dropdown-menu` (38 px rows;
  `accent-terracota|cobre|cayena|azafran|oliva|vino|cobalto|gris`); a
  transparent `settings-dropdown-dismiss` layer closes the open menu on outside
  click; live `theme-preview` (140 px) below uses reduced warm Rune aurora,
  token-coloured sample controls reflecting the selected accent, the flat brand
  mark (no metal rim) and a glass chip that only blurs when `experimental_glass`
  is on; Apariencia; Movimiento; Fuente.
  Two columns (Actualizaciones + Perfil | Seguridad with Passkeys + Sesión);
  Mapa card (Estilo del mapa; for Courier admin: Seguir a los couriers / Mover
  libremente + “Más opciones del mapa” revealing Vista inicial and Actualizar
  posiciones; then Tu ubicación); Atajos + Datos (dynamic version, “MIT +
  NOTICE · código disponible”, credits); **Experimental** (section 11: four Rune
  Lab preview tiles `settings-exp-preview-aurora|glass|metal|wow` with
  Activa/Apagada status + persisted toggles Campo aurora Rune / Cristal y
  desenfoque / Cristal cálido / Contraste editorial, all ON by default, plus
  reset; keys stay `settings-exp-*`/`experimental_*`, descriptions:
  "Superficies mate y marca plana con luz cálida, sin reflejos metálicos",
  "Más profundidad y movimiento en auroras y acentos Rune", lab tile titles
  "Cálido"/"Marca plana" and "Wow"/"Sombra cálida"); **Desarrollador**
  (section 12: persisted HUD toggle mounting `developer-hud` (default OFF),
  version, renderer, theme/appearance, active layers "Aurora · Cristal · Cálido ·
  Contraste" (`experimental_wow` shows as "Contraste"; lab tile stays
  "Wow"/"Sombra cálida"), live fps, "Ritmo de cuadros" `60 fps · 120 Hz · 15 Hz`,
  live token colour strip `settings-dev-tokens`). Reset
  preferences/session use a 440 px confirmation dialog with Cancelar focused
  first; reset restores Carbón, Terracota accent, Sistema and motion.
- **Onboarding**: all seven theme radios visible at once (Carbón, Crema, Matcha,
  Terracota, Café, Cobalto, Gris) with colourway dots and reduced warm Rune aurora band +
  right wash/vector contours (no radial glow or conic sheen), flat brand mark,
  matte `onb-craft-chip` theme chip, numbered feature tiles (Cerca de ti, Pedidos
  de esta sesión, Hecho para teclado with warm matte keycaps), Apariencia
  Sistema / Claro / Oscuro, Esc/instant-apply footer hint, matte accent start
  button.
- **Courier admin Panel**: 4 KPI tiles + courier picker + side-by-side
  map/detail (map ≈1.6 grow, min 440; selected courier detail ≈1 grow, min 320);
  honest "Sin servicio"/"Solo datos locales" without a node.
- **Administración**: simplified disclosure-based layout — Servicio de tu
  agencia (status, activate/retry, check connection, diagnostics disclosure),
  Privacidad y datos (cleanup disclosure with retention presets/toggles + apply
  confirmation), Actividad reciente (3 recent + “Ver toda la actividad” opening
  a virtualized audit list), Más opciones (session-only role preview).

## Verification (mandatory for UI changes)

```sh
cargo test
```

Named scenes and synthetic catalog/merchant/Fleet fixtures are `#[cfg(test)]`
only; production/dev binaries have no built-in scenes or demo catalog. UI
checks drive Rune `Runtime` tests through `cargo test` across all seven themes,
both appearances and all eight accents. The legacy perf script needs a catalog fixture or live
cached catalog; report any performance check not run honestly. No mock data, no
fake counts, no dead buttons, honest empty/loading/error/stale states. Original
project brand assets (B3 Beacon mark and app icons) are under MIT `LICENSE` +
`NOTICE.md` and documented in `ASSETS.md`; historical catalog photos,
`landing-hero.webp` and `assets/media/*` are excluded absent documented rights
(production builds fetch live LUMON API media).
