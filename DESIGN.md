# LUMON Desktop — Design Direction (v0.4)

The canonical design specification for the **source-available** Lumon Desktop
app (MIT `LICENSE` plus the `NOTICE.md` usage restriction — not OSI-approved
open source). All screens, tokens and motion live in `src/theme.rs`, `view.rs`,
`ui.rs`, `marketplace_ui.rs`, `merchant_ui.rs`, `home.rs`, `explore.rs`,
`storefront.rs`, `deals.rs`, `shop.rs`, `tracking.rs`, `notifications.rs`,
`onboarding.rs`, `location.rs`, `map_tiles.rs`, `map_cache.rs`, `palette.rs`,
`roles.rs`, `merchant.rs`, `agency.rs`, `agency_ops.rs`, `fleet_node/`,
`settings.rs`, `auth.rs`, `auth_validate.rs`, `cloud.rs`, `transition.rs`,
`updater/`, `toasts.rs`, `photos.rs` and `icons.rs`. If code and this document
disagree, fix one in the same change.

> **Canonical precedence (Quiet Interface):** 1.1 and the v0.4 hierarchy rules
> (15) are the source of truth and override older component anatomy below
> whenever they conflict. The direction is warm matte editorial food-marketplace:
> opaque matte surfaces, 1 px hairlines, user-selectable accent (default
> Terracota), soft warm-black shadows, the reduced warm aurora shader and the
> location gate's floating liquid-glass address box.
> Category/sort/
> favorite quick chips use solid warm cream in dark (charcoal in light) with
> canvas ink (`marketplace_ui::chip_row`); filter rows, choice pills and other
> controls use `accent_soft` + `accent_text` + 1 px `accent_border` hairline -
> never a filled accent block or accent-only border. Unselected interactive
> controls use `control_border`. Accent fill is reserved for the primary CTA,
> active progress and active indicators. Geometry: cards 18, popovers 20,
> panels 22, dialogs 26, controls 12 (`ui.rs`); buttons 44 / 40 / 32; inputs 40.
> Text on accent fills uses opaque `on_accent` at full opacity; hierarchy comes
> from size and weight, not alpha. Soft ambient warm shadows and the reduced
> warm aurora (section 14) and the location-gate liquid-glass address box are
> documented exceptions; data panels stay opaque.
> No coloured accent glow/halo on buttons or panels. Map markers are a
> documented colour exception driven by a shared marker descriptor and legend
> (5, "Map surfaces").

## 1. Brand position

LUMON is a contemporary neighborhood marketplace rooted in Limón, Costa Rica,
built for Limón and beyond, connecting customers, local businesses and delivery
partners. The desktop app must beat delivery apps on clarity and speed:
**commercial + operational** at once — warm enough to shop, dense enough to run
a business, calm enough to live in all day.

- Brand mark: **B3 Beacon** — two symmetric solid panels, canonical geometry
  rotated 180° about (256, 256), drawn in `t.brand` (cream `#F5F2EB` on Carbón
  dark, charcoal `#1C1917` on light). No text inside the mark, no gradients, no
  outlines, no rotation; `brand_orb` renders it as a flat theme-tinted SVG icon
  (no circle, shader, shadow or animation). **Asset note:** the B3 Beacon mark
  and app icons are original LUMON Desktop project brand assets under MIT
  `LICENSE` + `NOTICE.md` and documented in `ASSETS.md`; historical catalog
  photos, `assets/photos/landing-hero.webp` and `assets/media/*` are excluded
  from public credits and not redistributed until rights are documented (see
  `AGENTS.md`, “Docs, credits and asset exclusion”).
- Position: a native Rust + Rune window with no webview and no JavaScript; the
  UI must read as purpose-built software, never as a web template in a frame.
- Current version is **0.5.1**. Version copy is
  dynamic from `updater::current_version()` (crate version), never hardcoded in
  views. Windows is the supported first-class path; automatic updates are
  Windows-only.

## 1.1 Quiet Interface (UI polish)

Vercel/opencode-inspired discipline without erasing LUMON: one hierarchy per
view, fewer words, restrained accent, generous rhythm.

- **Hierarchy:** one page title, one section title (`SECTION_TITLE`), item title
  (`CARD_TITLE`), then metadata (`CAPTION`). Remove decorative eyebrows, accent
  bars, duplicate subtitles and count capsules from normal chrome.
- **Copy:** Spanish Costa Rica, sentence case, one idea per line, concrete
  verbs. Empty state = title + at most one short line + one action. Errors =
  inline cause + one recovery. Honest states (`Sin servicio`, `Solo datos
  locales`, `Sin señal`, `Próximamente`, timestamps, map attribution) stay.
- **Accent:** accent fill only for the primary CTA/active indicator; quick
  category/sort/favorite chips use solid warm cream in dark (charcoal in light)
  with canvas ink (`marketplace_ui::chip_row`); filter rows, choice pills and
  other selected pills use `accent_soft` + `accent_text` + `accent_border`
  hairline; hover is colour-only and never an accent border. Unselected
  interactive controls use `control_border` (3:1 non-text contrast).
- **Geometry:** panels 22, dialogs 26, popovers 20, cards 18, controls 12
  (`CARD_RADIUS=18`, `POPOVER_RADIUS=20`, `DIALOG_RADIUS=26`,
  `CONTROL_RADIUS=12`; sidebar/panel `PANEL_RADIUS=22`), chips pill; primary
  buttons 44, inputs/secondary 40, compact controls 32, titlebar controls 32
  (titlebar height 40). Page gap 24, card pad 16, heading-content 10, grid gap
  12. Outer surfaces and passive cards use `panel_border`; interactive controls
  use `control_border`; internal separators use `divider`.
- **Surfaces:** warm matte and opaque (panel → card/row, no nested cards
  outside modals); no coloured accent glow/halo on buttons, cart badge, toggles,
  selected chips, theme swatches or panels. `theme::shadow(t)` is warm-black
  (dark alpha 0.44 / light 0.12). Scroll containers (Home, Explore results,
  Storefront, Favorites, Settings, merchant pages, product window, checkout
  cart/fulfillment/payment/review/done, orders and tracking) keep 32 px bottom
  padding so bottom rows/prices are never clipped.
- **Motion:** keep SNAPPY press feedback and existing reduced-motion cuts.
  Two shaders are active: the reduced warm `aurora` behind veils on
  landing/onboarding/settings preview/hero/app ambience (clocked when animated
  and not Reduce Motion), and `liquid_glass` only on the location-gate floating
  address box (still glossy pose under Reduce Motion); flat BEACON mark;
  pulse on live/unread state; modal scrims may blur (the theme-preview glass
  chip only when `experimental_glass` is on). Titlebar capsules and the Ctrl K
  keycap are flat, and the command palette top line is a 1 px `panel_border`
  hairline. No metallic/gamer effects, no layout springs on data grids, no
  decorative loops over data, no fire/electric/CRT effects.
- **Shared primitives:** `src/ui.rs` (section header, focus helpers, count,
  quiet action, empty block, buttons, choice groups, disclosure, radii),
  `src/marketplace_ui.rs` (product/business cards, `chip_row`, `catalog_search`),
  `src/merchant_ui.rs` (ops headers, metric grid, badges, buttons, fields,
  modal shell, admin `toggle_switch`/`toggle_row`). Existing element keys,
  roles, labels and actions stay stable.

### Interaction and feedback

- Shared action buttons use 12 px corners (`CONTROL_RADIUS`), including
  merchant and Fleet forms. Keep 4.5:1 label contrast for resting, hovered and
  pressed primary actions.
- Use one product name per card. Suppress a category that repeats it. Keep
  prices aligned and give favorite and quick-add controls 32 px targets. Keep
  product cards at their fixed metrics so price/options stay visible at
  1280×800 without scrolling.
- Only delivery activates courier chat. Pickup uses “Listo para retirar” and
  “Retirado”. Local checkout must disclose that no payment or dispatch occurs.
- Keep category management collapsed on Negocio products. Distinguish local
  listings from the bundled read-only catalog. Signed-in ownership still applies.
- Session deletion and preference resets require explicit confirmation. Start
  focus on Cancelar. Escape and outside clicks cancel without erasing data.
- Password fields offer a labelled Mostrar/Ocultar reveal toggle; confirmation
  and new-password fields are controlled independently.
- Local map markers may use accent fills as a documented exception (§5, “Map
  surfaces”); everywhere else the quiet accent rule applies.
- The current sections 1.1 and 15 supersede legacy component descriptions.

### Landing cover (launch)

`src/landing.rs` is the full-window branded cover shown on every launch and
after sign-out, not an operational workspace. It keeps the centered composition
and copy ("Tu barrio es un mundo."), is theme-aware in all seven styles and both
appearances, and is the primary ambient surface allowed the following effects.
A restored signed-in session stays on the landing briefly
(`LANDING_AUTO_ENTER_SECS = 1.15`, driven by pure `landing::step_auto_entry` and
`advance_auto_entry`) and then auto-enters the app; sign-out returns to the
landing with the auth overlay. A signed-in account without a saved location
opens the clean location gate ("Location gate" below) after the landing exits.

- The warm aurora Rune `ElementShader` field (`src/rune_fx.rs`,
  `src/fx/aurora.wgsl`) mixes theme colours with fine grain at reduced warmth,
  follows the pointer through a `Live` uniform, and settles to a still frame
  under Reduce Motion. A flat theme-tinted Beacon SVG (`brand_orb`,
  `landing-orb`) anchors the wordmark: no orb, circle, shader, shadow or
  animation (no liquid-metal pass).
- The bundled coconut-world artwork is split into three internal art layers:
  town/palms (`coconut-town.webp`, back), coconut body and road
  (`coconut-base.webp`, mid) and the delivery scooter (`coconut-scooter.webp`,
  front). They are composed together inside one pointer-reactive world layer
  (no independent live transforms per art layer, which caused seams).
  `coconut.webp` remains the source artwork.
- Pointer-reactive depth uses `Live` bindings (`on_pointer_move_local` +
  `tx.live_only()`): the aurora reacts through its pointer uniform, every
  far/mid icon (rings, dots, beacons, citrus) carries its own small
  `live_offset`, and the whole coconut world pans/tilts as one composed `Live`
  layer (`world` offset + `tilt_x`/`tilt_y`). Full-window atmosphere/glow
  layers and nested art layers stay static, avoiding GPU tile seams/cuts while
  the pointer moves. Reduce Motion disables the bindings; leaving the window
  resets them.
- The two action pills use theme tokens: the primary CTA is matte accent fill
  (default Terracota) with `on_accent` ink and warm ambient shadow; the secondary
  uses a translucent tint (`panel` 78% + hairline + subtle top highlight,
  `control_border`) when glass is allowed, otherwise a higher-alpha opaque
  treatment. No plastic gloss, no metal rim, no accent glow and no per-pill
  blur pass. Hover/press uses a short scale spring (1.018 / 0.974) and 120-180
  ms curves.
- Entrance choreography is one-shot (wordmark, tagline, actions, world, field;
  under ~1.2 s). The wordmark has no text shadow. Loops are limited to slow
  warm aurora drift, breathing glows, the thin orbital ring around the flat
  Beacon and a tiny scooter idle bob; glow loops honor Reduce Motion. Reduce
  Motion disables pointer parallax, holds loops and the aurora at their calm
  pose and snaps the entrance to its final pose; controls remain usable
  immediately.
- Keep stable keys: `landing`, `landing-aurora`, `landing-orb`,
  `landing-wordmark`, `landing-tagline`, `landing-coconut`,
  `landing-version`, `landing-primary`, `landing-secondary`,
  `landing-drag`, plus `landing-coconut-{town,base,scooter}`.

No glass, blur, glow or parallax layer is allowed over operational data,
panels or forms. Modal scrims may blur the workspace behind opaque dialogs;
the landing cover, onboarding band, theme preview and hero aurora are the
documented ambient exceptions.

## 2. Themes

Seven matte editorial theme styles in Ajustes (`src/settings.rs`),
onboarding and the command palette cycle:

| Style | Label / role |
|---|---|
| `Mono` (default) | **Carbón** - warm charcoal `#121110`, surface `#1B1918`, hover/active `#262321`, cream ink `#F5F2EB`; light paper `#F7F5F0` / `#FFFFFF`; default Terracota accent (user-selectable). |
| `Color` | **Crema** - toasted cream paper with warm accents. |
| `Emerald` | **Matcha** - organic olive green on matcha paper. |
| `Sunset` | **Terracota** - matte clay and roof-tile reds. |
| `Violet` | **Café** - espresso, cocoa and creamy milk. |
| `Cobalt` | **Cobalto** - deep matte cobalt blue ink surfaces (navy `#0B111A`/`#121A26` dark, ice `#F0F4FA`/`#FFFFFF` light); added alongside the five warm themes, not replacing them. |
| `Gray` | **Gris** - neutral white/black/gray surfaces and ink (dark `#0A0A0A`/`#141414`, light `#F2F2F2`/`#FFFFFF`; #FAFAFA/#0F0F0F ink) with the Gray base accent; no warm tint. |

Enum variants, option keys (`theme-mono|color|emerald|sunset|violet|cobalt|gray`),
`ThemeStyle::ALL` order is Mono -> Color -> Emerald -> Sunset -> Violet ->
Cobalt -> Gray and `next()` cycles through all seven; aliases `carbon`, `crema`,
`matcha`, `oliva`, `terracota`, `cafe`, `cobalt`/`cobalto`/`azul`/`ultramar`,
`gris`/`gray`/`neutral`/`neutro`/`blanco`/`negro` are accepted
in command palette/env/persistence (legacy `ultramar` now resolves to Cobalto). Appearance is a separate axis: `Sistema` (follow OS
via `cx.system_dark()`), `Claro`, `Oscuro`. `State` holds
`theme_style: ThemeStyle`, `accent: AccentStyle` and `appearance: Appearance`;
`view.rs` resolves `dark` and calls `theme::tokens_with_accent(dark, style, accent)`. Never mix dark chrome with light
panels.

### 2.1 Token system (v0.4)

Tables in `src/theme.rs` are the single source of truth, authored from OKLCH
anchors and checked by `theme::contrast_tests` (WCAG 2.2 AA, linear-light alpha
compositing, all surfaces and soft tints; thresholds unchanged):

- **Surfaces:** `canvas`, `workspace` (`canvas.mix(panel, 0.55)`: the subtly
  differentiated workspace-panel tone while the sidebar stays transparent over
  the root canvas/aurora), `panel`, `panel_alt`, `control`, `control_strong`,
  `hero_from`, `hero_to`. All seven matte themes keep a consistent lightness
  ladder across dark and light, with neutral surfaces tinted by the theme hue
  (Carbón is a quiet warm charcoal, near-neutral; Gris is pure neutral
  white/black/gray with `neutral_tokens`, neutral ink and the Gray base accent).
- **Accent tokens** come from the selected `AccentStyle` (default **Terracota**,
  user-customizable in §2.3): default Terracota is dark `accent` `#CC4A12`,
  `accent_hover` `#C7440D`, `accent_press` `#B83B09`, `accent_text` `#FFC4A8`,
  `accent_border` `#FF9A6B`, `accent_indicator` `#FF7A3D`, `on_accent` white,
  `focus` `#FFB38F`; light `accent` `#C2410C`, `accent_hover` `#A8360A`,
  `accent_press` `#8F2D07`, `accent_text` `#9A3412`, `accent_border` `#B93A0A`,
  `accent_indicator` `#C2410C`, `on_accent` white, `focus` `#9A3412`.
  `accent_soft` is 16% dark / 12% light; `accent_wash` 9% / 8%.
- **Text and status:** dark `text` `#F5F2EB`, `text_secondary` `#B8AFA4`; light
  `text` `#1C1917`, `text_secondary` `#645B53`. `warning` is amber, `success`
  sage/olive, `danger` warm red, `info` warm blue; semantic status soft tokens
  (`success_soft`, `warning_soft`, `danger_soft`, `info_soft`) use 10% alpha.
- **Borders:** `panel_border` and `divider` are subtle passive hairlines;
  `control_border` is the 3:1 boundary for inputs, secondary/quiet buttons and
  switches; `accent_border` is the 3:1 selected hairline; `accent_indicator`
  drives active rails and dots.
- **Text and action tokens:** `text`, `text_secondary`, `brand`, `hover`,
  `press`, `focus`, `accent`, `accent_hover`, `accent_press`, `accent_text`,
  `accent_soft`, `accent_wash`, `on_accent`.
- **Status and overlay tokens:** `success`, `success_soft`, `warning`,
  `warning_soft`, `danger`, `danger_soft`, `info`, `info_soft`, `scrim`.
- `theme::shadow(t)` returns the soft warm-black ambient shadow tint
  (`r: 0.035, g: 0.025, b: 0.02`; alpha 0.44 in dark, 0.12 in light).

Every text/caption/accent/status pair meets 4.5:1 on every surface and on
alpha-composited soft tints; focus rings, accent indicators/borders and
`control_border` meet 3:1. Status is never encoded by colour alone.

### 2.2 Theme identities and pickers

| Style | Identity |
|---|---|
| `Mono` (default) | **Carbón** - warm matte charcoal and cream editorial ink with the default Terracota accent (eight accents selectable). |
| `Color` | **Crema** - toasted cream paper with warm accents. |
| `Emerald` | **Matcha** - organic olive green on matcha paper. |
| `Sunset` | **Terracota** - matte clay and roof-tile reds. |
| `Violet` | **Café** - espresso, cocoa and creamy milk. |
| `Cobalt` | **Cobalto** - deep cobalt blue ink surfaces with matte hairlines. |
| `Gray` | **Gris** - neutral white, black and grays with neutral ink and the Gray accent. |

Appearance is a separate axis: `Sistema` (follow OS), `Claro`, `Oscuro`.
Never mix dark chrome with light panels. Onboarding shows all seven styles as
compact radios at once; Ajustes selects them from the **Tema** dropdown
(`settings-theme-dropdown`, see section 2.3/settings), persist locally and
switch live without masking. The dropdown trigger shows a dark/light mini
swatch pair + current label; its anchored menu shows compact dark/light
preview swatches, descriptions and a check. A live `theme-preview` card
(reduced warm Rune aurora, frosted glass chip when `experimental_glass` is on,
vector curve, token-coloured sample controls reflecting the selected accent and
flat brand mark; no metal rim) stays below the dropdown rows. The
command palette offers direct named theme actions, explicit
Sistema/Claro/Oscuro appearance actions and `Usar acento <label>` actions with
keywords.

**Token rules:** use only the `Tokens` fields listed here; call sites must not
invent ad-hoc accent/alpha borders. Accent is reserved for the primary CTA,
selected nav/category/tab/option, active step, focus, action badges, interactive
highlights and the documented map-marker exception - never decoration.
Quick category/sort/favorite chips use `marketplace_ui::chip_row` solid
cream/charcoal selection; filter rows and choice pills use `accent_soft` +
`accent_text` + hairline. Semantic colours only for real status. Surfaces stay
matte/opaque; depth is 1 px hairlines plus soft warm ambient shadows and the
reduced warm aurora rules in section 14.

### 2.3 Accent customization

`theme::AccentStyle` provides eight curated accents for buttons, indicators,
cart count, badges and focus rings. All are validated by
`theme::contrast_tests::every_accent_meets_contrast_across_themes_and_appearances`
across all seven themes × dark/light:

| Accent | Key | Dark accent / ink | Light accent / ink |
|---|---|---|---|
| **Terracota** (default) | `terracota` | `#CC4A12` / white | `#C2410C` / white |
| **Cobre** | `cobre` | `#B06131` / white | `#A65324` / white |
| **Cayena** | `cayena` | `#CE443A` / white | `#B3261E` / white |
| **Azafrán** | `azafran` | `#E0A12E` / `#241503` | `#855600` / white |
| **Oliva** | `oliva` | `#7E9B4E` / `#12170A` | `#4F6B2A` / white |
| **Vino** | `vino` | `#C0486C` / white | `#8F2947` / white |
| **Cobalto** | `cobalto` | `#3B6EEA` / white | `#2557C7` / white |
| **Gris** | `gris` | `#DCDCDC` / `#111111` | `#171717` / white |

Each accent supplies `accent`, `accent_hover`, `accent_press`, `accent_text`,
`accent_soft`/`accent_wash` (16%/9% dark, 12%/8% light), `accent_border`,
`accent_indicator`, `on_accent` and `focus`. `theme::tokens(dark, style)` stays
the default Terracota palette; `theme::tokens_with_accent(dark, style, accent)`
is used by `view::view`; `theme::accent_swatch(dark, accent)` feeds pickers and
adapts to appearance.

`State.accent` defaults to Terracota; `State::set_accent` switches the accent
live. Persistence writes `accent=<key>` (`AccentStyle::key()` /
`from_key()` with aliases `terracotta`/`naranja`/`default`, `copper`, `rojo`/
`tomate`, `azafrán`/`ambar`/`ámbar`, `verde`/`matcha`, `borgona`/`borgoña`,
`cobalt`/`azul`/`ultramar`/`blue`, `gris`/`gray`/`grey`/`neutral`/`neutro`/
`blanco`/`negro`/`monocromo` for Gris).
Ajustes → Preferencias places a compact "Color de acento" dropdown row inside
the Estilo block (`settings-accent-dropdown`: 18 px accent dot + current label
+ chevron; key `accent-<key>` options live in the anchored
`accent-dropdown-menu`, not inline). Selecting an option updates all buttons,
indicators, cart count, badges, focus and the theme preview instantly and
closes the menu; clicking outside (`settings-dropdown-dismiss`) closes it.
"Restablecer tema" plus the Preferences reset restore Terracota. The command
palette lists `Usar acento <label>` actions with keywords. Tests:
`settings_accent_picker_switches_persists_and_resets`,
`palette_sets_named_accent`, `accent_styles_round_trip_keys_and_labels` and
`every_accent_meets_contrast_across_themes_and_appearances`.

## 3. Typography (Space Grotesk via Rune; selectable in Ajustes)

| Style | Size / weight / line | Use |
|---|---|---|
| DISPLAY | 38 / 700 / 40, tracking -1.1 | hero headline only |
| PRODUCT_TITLE | 22 / 700 / 27, tracking -0.3 | product window, onboarding title, confirmation |
| SECTION_TITLE | 17 / 600 / 24, tracking -0.15 | page/section titles, dialog headers |
| PANEL_TITLE | 15 / 600 / 20, tracking -0.1 | card titles, dialog section titles |
| CARD_TITLE | 14 / 600 / 19 | product/business names, rows |
| PRICE / PRICE_LG | 15/700 · 20/700 | prices, line totals, order totals |
| NUMERIC | 15 / 700 / 20 | hero stat values, merchant price pills |
| STAT | 22 / 700 / 26, tracking -0.3 | merchant KPI values, rating summary |
| BUTTON | 14 / 600 / 20 | primary/secondary buttons |
| BODY | 14 / 400 / 21 | copy, descriptions, empty-state body |
| NAV_LABEL | 14 / 500 / 20 | sidebar nav, toast text, cart button |
| TAB_LABEL | 13 / 500 / 18 | sort/filter/option pills, small buttons |
| CHIP_TITLE / CHIP_SUB | 13/500 · 11.5/500 | chip title/sub, profile chip |
| SMALL_BOLD | 11.5 / 600 / 15 | banner category label |
| CAPTION | 12 / 500 / 16 | metadata, hints, counters |
| EYEBROW | 11 / 700 / 14, tracking +1.3 | uppercase overlines only |

No other text style. Uppercase is limited to EYEBROW overlines and the
existing overline labels (“EXPLORA”, “PARA TI”, “DESCUBRE”, “SEGUIMIENTO”,
“AVISOS”, “UBICACIÓN”, “CATÁLOGO COMPLETO”, “PERSONALIZACIÓN”, “REPORTES”,
“CONTROL DE AGENCIA”, “SELECCIÓN DEL BARRIO”); sentence-case metadata stays
sentence case.

## 4. Layout architecture

- **Titlebar**: 40 px, borderless, no divider, whole bar `window_drag()`. Left:
  sidebar toggle 30×30 (radius 10). Collapsed sidebar shows Beacon 15 + "LUMON"
  (CHIP_TITLE) in the freed slot. Cliente right: command capsule (“Comandos”),
  notifications bell capsule, cart capsule, over the native window-control
  inset; every button calls `no_window_drag()`. Comandos/Avisos/Carrito
  capsules are flat opaque `control` fill + `panel_border` hairline (no shadow);
  the Ctrl K keycap is flat. A “Mostrar chat” capsule appears while an active
  order's chat is collapsed.
- **Sidebar**: ~20% of window width (clamp 220–320), `t.panel` fill with a 1 px
  right hairline. **Composition is fixed**: brand slot, nav, profile and dynamic
  version line keep the same order and positions; only finish changes. Brand
  lockup: flat theme-tinted `BEACON` SVG (`brand_orb`, no orb/circle/shader/
  shadow/animation), "LUMON" wordmark and `Desktop · {theme label}`. Nav pills
  38 px high, radius 10, 26 px icon tile + NAV_LABEL; active pill uses
  `control_strong` fill, `panel_border` hairline at 70%, `t.text` ink and a
  3 px `accent_indicator` rail at the left edge (default Terracota; content
  selection follows §1.1: quick chips use `chip_row` cream/charcoal, filter
  rows/choice pills use `accent_soft` + `accent_text` + hairline). Cliente
  badges: Pedidos = order count, Favoritos = favorites count (h 18, min-w 18,
  radius 9; selected accent fill when active, `control_strong` otherwise).
  Bottom: profile chip (48 px capsule, radius 24, `control`/translucent;
  neutral 32 px avatar disc + 9 px accent status dot, role label, account email
  when signed in, chevron) and the
  dynamic version line (`Hecho para Limón y el mundo`, from
  `updater::current_version()`; currently `0.5.1`). Signed-in accounts open an
  account popover with "Cerrar sesión"; pre-auth/headless scenes keep the
  profile cycle. Collapsing hides it instantly; panels expand.
- **Panels**: radius 22 (`PANEL_RADIUS`), 1 px hairline, padding 18, gap 12;
  `panel_shell` uses opaque `t.canvas` fill (the sidebar uses `t.panel`) plus a
  soft ambient shadow; panels row gap 10, outer padding 12. Cliente Inicio
  defaults to the full-bleed map home (`home-map`, same radius/hairline/shadow,
  zero panel padding); the catalog feed keeps `panel_shell`. With an active
  order + Cliente, the temporary customer↔courier chat mounts as `panel-right`
  (40/40 split) and disappears when the order is gone.
- **Dialogs**: centered on `t.scrim`, radius 26 (`DIALOG_RADIUS`), hairline
  border, `clip_rounded`. Sizes: product 780×540, checkout 640×560, location
  660×≤680, tracking 640×600, onboarding 660×520, command palette 640×520.
  Dismiss only on outside click, X button or Escape (`.modal_tx(true, …)`);
  clicking inside never closes.
- **Popovers**: notifications pinned top 46 / right 14, 340 wide, max-h 420,
  radius 20 (`POPOVER_RADIUS`). Toasts pinned bottom 16 / right 24, gap 8.
- **Scroll**: main panels scroll inside `panel_shell` with `scroll_edge_fade(16.0)`;
  Home (`home-scroll`), Explore results, Storefront, Favorites, Settings,
  merchant pages, product window, cart/fulfillment/payment/review/done
  checkout steps, orders and tracking scrollers carry 32 px bottom padding so
  bottom rows/prices are never cut; the map-home card scrollers
  (`home-map-businesses`, `home-map-products`) keep the same 32 px bottom
  padding; dialog bodies scroll in their own column.
  Explore mounts one opaque panel view per navigation.
- **Windows-first**: the supported build/update path is Windows x64; document
  other targets as best-effort.

## 5. Components

### Map home (Cliente Inicio, default)

`src/map_home.rs` is the default Cliente Inicio view (`home_catalog == false`).
The workspace panel (`home-map`, radius 22, 1 px hairline, warm ambient shadow,
full-bleed with no padding) is the live tile map: `home-map-stage` fills the
panel and hosts the 768:310 projection scaled to cover (`home-map-canvas`),
using the active `map_layer` with its attribution (`home-map-attribution`,
bottom-left) and the saved user-location pin (`home-map-user-pin`, 22 px
`panel` + 2 px accent border + 8 px accent core). The viewport is centered on
the saved user location (`view_center`: session pan or `user_location`, fallback
center); the saved `location=` preference is the area the map returns to on
launch and via `home-map-locate`. Drag pans the cover projection, wheel and
`home-map-zoom-in` / `home-map-zoom-out` (36 px round `panel` buttons,
bottom-right) zoom 9..layer max (default 13). `home-map-locate` sits below the
top-right `home-map-location` pill ("Ubicación" + saved label, opens the
location modal). Applying a new location recenters the map, clears card detail
and resets the zoom; the session camera (`home_map_center/zoom/drag_start`) is
not persisted, the user location always is.

Markers: every catalog business with valid registered coordinates (public card
`lat`/`lng`; missing or invalid coordinates are never replaced by a placeholder)
is plotted at its exact projected point through one shared descriptor
(`business_marker_style`): accent-filled circles with `STORE_ICON` and a
`panel` rim (30 px / 2 px rim unselected, 38 px / 3 px rim selected, painted
last), the documented map-marker accent-fill exception. Markers outside the
visible cover viewport are skipped. A bottom-right legend pill
(`home-map-legend`; compact swatches below 660 px panel width) identifies
"Negocios" and "Tu ubicación".

Minimal floating card (`home-map-card`, absolute left 16 / top 70, width clamp
292..360, height clamp 220..520, radius 20, opaque `panel`, hairline, soft
ambient shadow):

- **List view** (`home-map-list`, `home-map-businesses`, 32 px bottom padding):
  header "Negocios" (PANEL_TITLE) + located count caption and the saved-location
  line (MAP_PIN 12). `home-map-fit` ("Ver todos") appears when no marker is
  visible in the uncovered map area and fits all located businesses. Rows are
  60 px (`home-map-business-{idx}`, radius 14, hover `hover`): 42 px radius-11
  business photo, name TAB_LABEL, caption "category · distance · availability"
  from real distance / `is_open`, CHEVRON_RIGHT. Loading/empty states are
  honest.
- **Detail view** (`home-map-detail`): clicking a business row or map marker
  (`home-map-marker-{idx}`) stores `home_map_business` and shows that
  business's products inside the same card (never the storefront panel).
  Header: 32 px round back button (`home-map-card-back`), business name + meta.
  `home-map-products` (32 px bottom padding) lists 56 px rows
  (`home-map-product-{idx}`): 42 px radius-10 product photo, name (2 lines),
  PRICE right, chevron; a click opens the shared product window
  (`State::open_product`). Opening a business only recenters the map when its
  marker is outside the comfortable visible box. The card header also carries
  `home-map-card-toggle` (28 px round `Minus` button), which minimizes the card
  to a compact 40 px `Negocios · N` pill at the same left/top position and
  reopens it without losing the selected detail (`home_map_card_open`).
  List/detail swaps use `Transition::none()` (no ghost overlap).

Top-left `home-view-toggle` (40 px `control` track, radius 12) is the segmented
"Mapa" / "Catálogo" switch (`home-view-map`, `home-view-catalog`; active segment
`accent_soft` + `accent_text` + `accent_border`). Catálogo sets
`home_catalog = true` and renders the classic catalog feed (`src/home.rs`,
`home-scroll`) in `panel_shell`; its top row keeps search, location pill and a
compact "Mapa" return button (`home-view-map`). Session/role/auth changes reset
the session map camera/detail, never the persisted user location.

### Hero (Cliente catalog feed)
Wide banner is 192 px tall (144 px compact); radius 24 (`home-hero`), opaque
`panel` fill, hairline and soft ambient shadow. Layout keeps the 50/50 split:
copy left, photo right. No contours, glints, divider or metal rim. A reduced
warm Rune aurora (`hero-aurora`, intensity ~0.46 dark / 0.30 light, slow drift;
`experimental_wow` boosts depth/speed) sits under a panel-tone veil
(`hero-wash`). The three slides feature a product, the largest category and a
business ranked by open/distance (same catalog-driven selection as before;
without categories the second slide links to the full catalog).

Copy: amber dot + EYEBROW "SELECCIÓN DEL BARRIO", DISPLAY 38/40 title (2 lines),
a single-line BODY catalog caption, a 40 px primary accent CTA "Ver producto →"
(default Terracota; radius 12, `on_accent` ink, ARROW_RIGHT) and a warm
secondary "Explorar" control (`control` fill + hairline, CHEVRON_RIGHT). The
primary button reads “Ver producto”, “Ver categoría” or “Ver negocio”; its
accessible name identifies the item. The fact/price chip is a subtle translucent
pill (`canvas` 62% + hairline) bottom-left over the photo. Over the photo also
sit glass-style circular prev/next arrows (34 px, `canvas` 58%), a slide
counter pill and dots with 28 px hit targets and an 18 px active dot
(`accent`-filled active indicator), with top/bottom photo scrims.

With chat open omit the photo, caption and secondary action. The actual item
name becomes the 22 px PRODUCT_TITLE title (two lines). Reserve 104 px on the
right for the controls at the 960 px minimum window width.

### Top row
Search capsule 48 px (`marketplace_ui::catalog_search`): flat matte `panel`
fill, 1 px hairline, no shadow, focus ring, leading SEARCH 18, input
(placeholder "Buscar productos y negocios." / shorter with chat), optional
clear X 28 px, `/` keycap 24 px and a 34 px sliders filter button on the right.
Enter submits the search; the filter button opens Explorar with filters
visible (`explore_filters_open`). Home and Explore share search behavior:
editing resets the loaded page, clearing returns focus to the input. Plus the
40 px radius-12 location pill (`control` fill, hairline; 30 px `control_strong`
circular MAP_PIN tile, "Ubicación" + current user location or "Elegir
ubicación", CHEVRON_DOWN 14) and the compact "Mapa" return button
(`home-view-map`) that goes back to the map home.

### Categories
Section heading = shared section header with accent marker + SECTION_TITLE
"Categorías" ("EXPLORA" eyebrow on home); trailing count ("N categorías") +
"Ver todas" action + rail nav. Rail is a single horizontal row derived from
the catalog. Keep categories with at least one matching product in catalog
popularity order, capped at 16. Pill tiles h 40, radius 20, 30 px product-photo
thumb (radius 15), name TAB_LABEL, real count CHIP_SUB; "Todas" first.
**Selected quick chips use `marketplace_ui::chip_row`: solid warm cream in dark
(charcoal in light) with `canvas` ink**; unselected uses warm panel/control
tones. Never a filled accent block. Filter rows and option pills elsewhere keep
`accent_soft` + `accent_text` + hairline.

### Product card
Shared `marketplace_ui::product_card` (Home, Explore, Storefront, Favorites):
`PRODUCT_CARD_W=212`, `PRODUCT_CARD_H=238`, `PRODUCT_PHOTO_H=132`. Opaque
`t.panel` surface, radius 18, 1 px hairline + soft ambient shadow. Photo inset
6 px with 10 px inner radius (138→132 px high) and subtle warm top/bottom
scrims. Overlays: 32 px heart top-right (glass circle `canvas` 70%: HEART/CHECK,
selected accent fill when saved); 32 px quick-add/options circle bottom-right on
the photo — selected accent fill with `on_accent` PLUS for direct add, or
translucent dark (`canvas` 72%) with SLIDERS for products with options. No
promo badge, no price on the photo.

Meta below (no hard top border; pad 12 px, top 0, bottom 10, gap 2): name
CARD_TITLE clamp 2 lines; real business · category CAPTION (or description
fallback in compact contexts); spacer; **price** PRICE bottom-left and the
`accent_text` options label ("N opciones ›", singular "1 opción") with
CHEVRON_RIGHT bottom-right, or a muted chevron when no options. Click opens the
product window; quick-add adds directly when there are no options (toast) or
opens the window when options exist. The fixed height keeps price and options
fully visible in the initial 1280×800 Home view; Explore and Storefront virtual
grids use the shared `PRODUCT_CARD_H`. Sort pills, a `Favoritos` heart toggle
and the active "Solo {negocio}" chip use `chip_row`; clearing filters resets
the favorites toggle too.

### Business card
252 wide, radius 18, opaque `t.panel`, sorted by real haversine distance from
the user-entered location. Photo inset 6 px with 10 px inner radius (110 px
high) + subtle warm top/bottom scrims; translucent distance pill top-left
("1,2 km", CAPTION, `canvas` 72% + hairline), availability pill top-right
(`panel` 94%, success hairline when open), name CARD_TITLE + STAR 11
(`warning`) rating "5,0 (12)" or "Nuevo"; category · prep minutes CAPTION;
address + ARROW_RIGHT 14. Ambient shadow, hover accent border; click opens the
business storefront (`State::business_view`); it is not a filter toggle.

### Offers and Picks — "Para ti"
Offer cards are 296×108, radius 16, opaque `panel` with 96×76 photo; pick cards
are 250×104, radius 14, opaque `panel` with 56 px thumb. Picks rail is
`ui::rail` + `rail_nav` of at most 6 picks; category eyebrow, name clamp 2,
price + business. Scoring uses
real history first: affinity category +3, favorite +1, already in cart −2;
products outside history in the two largest catalog categories get +1 as a
lower-weight fallback. Header: with history “Para ti” + caption naming the
history that exists ("Según tus favoritos y pedidos", "Según tus favoritos" or
"Según tus pedidos") + count caption; without history “Descubre productos” +
"Del catálogo completo." + count. No "Personalizado" pill; never a fake
personalization claim.

### Recientes
Session-local strip shown after the product grid only when at least one valid
product window has been opened this session (`State::recent`, max 8, newest
first, no duplicates; stale indices filtered before the empty check). Header
"Vistos recientemente" + count + tonal "Limpiar" pill (info toast "Historial
limpiado"); horizontal rail row of 226×80 cards (radius 14, 56 px thumb
radius 10, category eyebrow, 1-line name, `price · business`). Tapping a card
reopens the product window and moves it to the front. "Vuelve a pedir"
(`reorder_section`) reuses placed orders when available.

### Explore browser
Explore mounts a single opaque panel view per navigation (no ghosting of the
previous view) and its results scroller carries 32 px bottom padding. See §15
“Explore filter column” for the fixed toolbar, split view, filter groups, photo
grid, compact list and pagination. One empty block offers a recovery based on
the query and the active filters, as described in §15.

### Product window
780×540, radius 26 (`DIALOG_RADIUS`); photo 42% / info 58%. Header 56 px: uppercase category
eyebrow (`text_secondary`) + business CAPTION, favorite toggle 30 px (checked =
accent_soft + accent hairline) and close 30 px. Body pads 18, gap 14:
PRODUCT_TITLE name; badge row — category pill (h 22, radius 11, accent_soft +
accent_text) + clock "N min" pill (h 22, `control`, hairline) + options count
when present; description BODY; option groups from the catalog — group title
CARD_TITLE, "Obligatorio" pill or "Hasta N" caption, option pills h 32 radius 16
with "+₡delta"; quantity row + stepper. Footer: total + PRICE_LG (with per-unit
line when qty > 1), primary "Agregar al carrito" 44 px or disabled "Elige una
opción" on `control`.

### Checkout
640×560, radius 26 (`DIALOG_RADIUS`). Header ~64 px: step caption "Paso n de 4" (hidden on Done) +
SECTION_TITLE title; 4-segment progress bar (h 4, radius 2, gap 4, accent for
segments ≤ current, `control_strong` after). Steps:

1. **Tu carrito** — rows pad 10 radius 14 (`control`) with 52 px thumb radius 12, name, "business · price", selected options, stepper, "Quitar" pill, PRICE line total; footer Subtotal + tonal "Vaciar" pill + primary "Continuar" ("Cerrar" when empty).
2. **Entrega** — pills "Recoger en el local" / "Delivery express"; pickup lists the businesses to collect from; delivery shows address capsule, delivery location row, map panel and the note "El negocio confirma el tiempo de entrega." Desktop local orders charge a flat delivery fee of **₡1.500** (pickup: "—").
3. **Pago** — pills "SINPE Móvil" / "Efectivo" plus disabled "Tarjeta" pill with "Próximamente" (no press). SINPE shows Nombre en SINPE, Teléfono SINPE, Referencia and the session note "Solo para esta sesión. Lumon no procesa pagos."; cash shows the pay-on-receipt note. Never imply card support.
4. **Confirmar pedido** — items card, Entrega/Pago summary cards, totals card: Subtotal, Envío (₡1.500 delivery / "—" pickup), **Servicio de plataforma ₡150**, Total PRICE_LG. The platform service fee is fixed per order; delivery fee is 0 for pickup.
5. **Pedido confirmado** — 64 px success_soft circle with success check 28 that pops in once (`Sequence` 0.34 s) inside a one-shot expanding success ring (`Sequence` 0.9 s, ends at opacity 0; reduced motion lands on the final pose). PRODUCT_TITLE "¡Pedido confirmado!", "Número LM-0001 · N artículos", Entrega/Pago/Total rows (including Envío and Servicio de plataforma), map for delivery, "Te avisaremos cuando el negocio acepte el pedido.", "Copiar número" pill, primary "Volver al inicio".

### Orders, timeline and tracking
Pedidos cards (radius 14, pad 14, `control`): number + "Confirmado" pill, 4-stage
segmented bar (h 6, radius 3; delivery: Confirmado / Preparando / En camino /
Entregado; pickup: Confirmado / Preparando / Listo para retirar / Retirado; only
stage 0 active in accent), up to 3 items + "+N más", "fulfilment · payment · N
art." + PRICE, "Volver a pedir" (h 30, radius 15, REPEAT 13; disabled with a
help reason when items are no longer available). Tracking dialog 640×600:
"SEGUIMIENTO", "Pedido LM-0001", "Confirmado" pill; vertical timeline (12 px
dots, 2 px rails) with real captions, then Resumen (items + Subtotal + Envío +
Servicio de plataforma + Total), Entrega (method, address, businesses, map when
delivery), Pago (method pill + SINPE note). Inactive stages stay muted; footer
"Guardado en esta sesión" + tonal "Copiar número" pill + "Cerrar". Never
advance a stage without backend data.

### Notifications
Titlebar bell capsule with unread badge (radius 7, accent, `on_accent`, capped
"9+"). Popover 340 wide, max-h 420, radius 16: "AVISOS" eyebrow + "Marcar
leídas"; rows with 26 px kind circle (Order = accent/accent_soft, Favorite =
danger/danger_soft, System = info/info_soft), CARD_TITLE title, CAPTION detail,
6 px accent unread dot; 1 px separators; newest first, max 20. Rows are buttons:
pressing marks the notice read, closes the popover and opens the matching
section (Order → Pedidos, Favorite → Favoritos, System → Inicio). Empty: BELL 28,
"Sin avisos", "Los pedidos y novedades aparecerán aquí."

### Location modal and map surfaces
Location modal 660×≤680, radius 20: eyebrow/label "UBICACIÓN", "¿Dónde estás?",
map panel (768×310, radius 16, layers + attribution), then user input form
(`location-label`, `location-lat`, `location-lng`; 40 px inputs, helper copy),
"Buscar dirección" (Nominatim geocode), "Usar mi ubicación" (Windows OS
permission via WinRT Geolocator; error shown inline when denied/unavailable) and
draft summary (`location-draft-summary`). The modal map is interactive for every
role: drag pans live (`location_draft.map_center`), plain wheel or the
`location-map-zoom-in` / `location-map-zoom-out` controls zoom 11..layer max
(`location_draft.map_zoom`), and a click picks `location_draft.lat/lng`
(placeholder label "Ubicación en el mapa" plus optional Nominatim reverse
geocode, never overwriting a typed label). The map pill reads "Arrastra · scroll
para zoom · clic para fijar"; search, device location and typed coordinates
recenter the view. No hardcoded zone pills or pulsing zone ring. Footer "Cancelar"
+ "Usar esta ubicación" validates label + lat/lng and saves the user location.
Location is user-entered everywhere (Cliente, checkout, tracking, Negocio maps);
distances derive from it.

### Location gate (launch → full map)

Shown after the landing exits when the signed-in account has no saved location
(`location::setup_overlay`, full-window `location-setup`, session-only
`location_setup`). Stage one is only the centered address input on the plain
theme canvas (`location-setup-input-stage`): 60 px flat `panel` search row with
SEARCH icon, text input `location-setup-input` (focused by the modal trap),
accent "Buscar" button (`location-setup-search`), caption "Escribe tu dirección
y presiona Enter para abrir el mapa." and a compact "Elegir en el mapa" button
(`location-setup-open-map`). No LUMON wordmark, beacons, citrus, coconut art or
other landing decoration appears in the gate.

Pressing Enter / "Buscar" on a non-empty address (or "Elegir en el mapa")
switches to stage two (`location-setup-map-stage`, opacity + subtle 1.03→1
scale transition, still the full-window `location-setup`): the live tile map
scaled to cover the whole window (`location-setup-fullmap`,
`location-setup-fullmap-canvas`) with the same drag/zoom/click behavior as the
modal map, zoom controls bottom-right (`location-setup-zoom-in`/`-out`) and
layer attribution bottom-left (`location-setup-attribution`). A resolved
Nominatim result centers the map, plants the accent pin (`location-setup-pin`)
and records `LocationDraft::resolved_label`; the result row
(`location-setup-result`, "Usar" button `location-setup-confirm`) and the
action button's CHECK icon appear only while `resolved_label` matches the
visible label, so editing the text invalidates the previous result and Enter
re-searches. Focus moves to the floating input (`location-setup-map-input`)
when the map opens so typing and Enter work immediately.

Floating at the top is the glossy liquid-glass address box
(`location-setup-map-box`, 58 px, radius 22): `BackdropBlur` (sigma 16) plus
`rune_fx::liquid_glass_surface` (warm two-ribbon liquid ripples, top gloss
sheen, soft bottom reflection and accent rim through theme tokens; no chrome or
metallic reflection; clock only when animated and not Reduce Motion, still
glossy pose otherwise). Enter in the focused box confirms the resolved address
or searches edited text; clicking the map picks a point and autosaves; both
paths call `location::apply_draft`, clear both gate stages and enter the app
with the location persisted. Error/hint pills (`location-setup-error`,
`location-setup-map-hint`) keep invalid/empty input honest. A saved location
skips the gate entirely; sign-out and entering the app reset both stages.

**Layers** (`src/map_tiles.rs`): four raster basemaps, labeled in Ajustes -
**Mínimo** (default; Esri light gray canvas, few labels/POIs), **Oscuro** (Esri
dark gray canvas), **Calles** (Esri street map) and **OpenStreetMap** (standard
OSM renderer). Esri layers top out at logical zoom 15; OSM reaches 18. Each
layer renders its own attribution — Esri credit line + "© OpenStreetMap
contributors" for Mínimo/Oscuro/Calles, "© OpenStreetMap contributors" for
OpenStreetMap — and the attribution must remain visible in every map caption and
in Ajustes → Datos.

**Tiles and cache**: interactive maps fetch rasters one zoom above the logical
zoom and draw at half logical size for 2× sharpness. Missing tiles are sorted
center-out and fetched in parallel on a bounded pool (6 workers for Esri, 2 for
OSM), with per-tile retry backoff. Tiles persist in a disk cache under the user
cache dir (`map-cache`, paths use only layer key + numeric `z/x/y`, max 2 MB per
tile) and restore without re-downloading. While a viewport loads, cached
ancestors (zoom in) and children (zoom out) cover their true bounds so panning or
zooming never flashes a bare background. The bundled Limón raster
(`map-limon.webp`) is only the offline/headless fallback.

**Zoom and picking**: Negocio maps drag live with incremental missing-tile
prefetch, +/− buttons (`map-zoom-in` / `map-zoom-out`) and Ctrl+scroll clamped
11..layer max, and click/tap picks into the business lat/lng fields (single focus
marker). The location modal map is interactive for all roles (drag pan, plain
wheel / +/− zoom, click pick). The Cliente Inicio map home is interactive too
(drag pan, wheel / +/− zoom 9..layer max, clickable business markers and card
controls) and centered on the saved user location; other static preview panels
outside the modal stay read-only. The Fleet map auto-fits around fresh fixes +
selected trail (or
honest fallbacks), or uses manual center/zoom clamped 9..layer max (manual max
17) when the admin pans/zooms.

**Pin marker exception**: map markers are the only accent-filled non-CTA
elements. The shared location pin is 22 px `panel` with a 2 px accent border and
an 8 px accent core (`zone-pin`); the map home reuses this style for
`home-map-user-pin`. Map-home business markers share `business_marker_style` +
`home-map-legend`: 30 px accent fill + 2 px `panel` rim + `on_accent` STORE icon
(unselected), 38 px / 3 px rim when selected, each at the shop's exact
registered `lat`/`lng` (no fanned offsets; shops without coordinates are
skipped). Fleet markers use one shared descriptor
(`node_marker`) and legend: live 24 px `text` fill, selected 28 px accent fill,
last-known/ghost 22 px `panel_alt` fill + `text_secondary` border, trail dot
6 px accent at 55%, trail head 9 px accent at 95%. Legend labels count "N en
vivo", "N última señal" and, when fresh samples exist, "Ruta 10 min". Stale (>120
s) or disconnected GPS is never shown as a live marker; ghosts are clearly
labeled with their last-known timestamp. Trail dots are inert and decimated to
at most 120 points.

**Map sheen**: none. Do not reintroduce the legacy animated map shimmer, zone
ring or hero glow.

### Chat panel
Only for Cliente with an active order (`panel-right`). Header "Chat temporal" +
status pill (`control`, hairline, 6 px accent dot, "Cliente ↔ Courier"). Empty:
CHAT 34 `t.brand`, "Sin mensajes todavía", explanation. Composer 46 px capsule
radius 23 with labelled input. No fake messages or auto-replies. Collapsible to
give the marketplace full width (`chat-collapsed`).

### Command palette
Titlebar capsule (h 32, radius 10, flat opaque `control` fill + `panel_border`
hairline, no shadow, COMMAND 14, "Comandos", flat "Ctrl K" keycap). Dialog
640×520, radius 20 with a flat 1 px `panel_border` top line (no accent glow):
search row 60 px; scrollable groups in fixed order Búsquedas recientes →
Acciones → Categorías → Negocios → Productos, each only when non-empty. Row
44 px, radius 10, icon 15 accent_text, CARD_TITLE label, CAPTION hint. Actions:
Ir a Inicio, Ir a Explorar, Ir a Pedidos, Ir a Favoritos, Ir a Ajustes, Abrir
carrito, Cambiar ubicación, Ver introducción, Cambiar perfil, named theme and
appearance actions, and `Usar acento <label>` with accent keywords. Max 12 rows;
empty "Sin resultados"; activating a row runs its action, closes and clears the
query.

### Toasts
Bottom-right stack, max 4, 2.8 s auto-dismiss via `wake_after`. Pill 44 px,
radius 22, `panel` fill, 1 px border in the semantic colour (`success` / `info`
/ `danger`), 22 px soft status circle with 12 px icon, NAV_LABEL text, X 12.
`role("status")`; click dismisses. Copy: "Agregado al carrito", "Guardado en
favoritos", "Pedido agregado al carrito", "Filtros restablecidos", "Historial
limpiado", "CSV copiado al portapapeles".

### Onboarding
First-run dialog 660x520, radius 26 (`DIALOG_RADIUS`), continuous corners with
soft warm ambient shadow, on a blurred scrim (`BackdropBlur`). 126 px header
band: reduced warm Rune theme aurora (`onb-aurora`), accent wash and vector
contours behind the flat Beacon mark + "LUMON" eyebrow, PRODUCT_TITLE
"Bienvenido a Lumon Desktop", body copy; **no radial glow or conic sheen**.
All ambient layers are inert and clipped to the band. Three feature rows
(`control`, 36 px accent_soft icon tile, icon 18): "Cerca de ti" (live catalog
counts), "Pedidos de esta sesión" (cart, delivery, payment, tracking) and
"Hecho para teclado" (warm matte Ctrl K keycaps). Preference radios mirror
Ajustes and apply immediately: **Tema** shows all seven styles at once - Carbón,
Crema, Matcha, Terracota, Café, Cobalto, Gris - each with a dark/light colourway dot, and
**Apariencia** offers Sistema / Claro / Oscuro. Footer "Ahora no" (closes on
Inicio) + matte primary accent "Explorar el catálogo" (closes and selects
Explorar). Dismisses on outside click, Escape or either button. Reopen from
Ajustes > Introducción or palette "Ver introducción".

### Settings — Ajustes
Full-page preferences layout replacing the workspace/sidebar while open:
two columns on the page canvas (`settings-page`, px 28, pt/pb 12, gap 28).
The right content fills the available width (no 820 px cap: header, group and
cards stretch to the trailing 28 px page padding, using the empty right space
on wide windows).
Left **settings navigation** (`settings-nav`, w 252): `settings-back`
("‹ Volver a la app", returns to `selected = 0` and restores the regular
sidebar/panels), search field (`settings-search`, bound to
`State::settings_query`, filters sections by label/title/subtitle/keywords),
and a scrollable list of grouped category rows (`settings-nav-0..8`,
icon + label, active `control_strong` pill, hover `hover`, `new_group` gap):
**Preferencias, Mapa, Rendimiento**, then **Actualizaciones, Seguridad**, then
**Perfil, Sesión**, then **Atajos, Datos**. Typing in search filters the list
and shows the first matching section (or a "Sin resultados" empty state).

Right **settings content** (`settings-content`) keeps a fixed header
(`settings-header`: page title + subtitle left, current
"Carbón · Sistema" caption right) above a per-page scroll
(`settings-scroll`, 32 px bottom padding) containing the section's group title
(`settings-group-title`, e.g. "General") and one full-width rounded opaque
group card (`panel` fill, 14 px radius, `panel_border` hairline, flat - no
drop shadow - px 16/py 4, gap 0).
Each setting is a `setting_row` (title 14/600 + muted 12/500 description left,
control right-aligned, py 9) separated by visible `panel_border` hairlines;
wide controls use `setting_block` (label/description above the full-width
control, py 8, e.g. theme swatches). One section card is mounted at a time, keyed
`settings-{theme,map,renderer,update,security,profile,session,shortcuts,data}-card`.

1. **Preferencias** (`settings_section = 0`, default; group "General",
   `settings-theme-card`): Apariencia 3-way track (Sistema/Claro/Oscuro, 300 px);
   Movimiento 2-way track (Sistema/Reducido, 220 px, persists
   `motion=reduced`); Fuente row (dropdown-style `settings-font-open` showing
   the current family; description lists its available variants; opens the
   font picker below); Estilo block (`theme-style-row`) with two compact
   right-aligned dropdown rows replacing the old inline swatch grids:
   `settings-theme-row` ("Tema") with `settings-theme-dropdown` (232×36
   `control` fill + `control_border` hairline, rounded 10, showing a dark/light
   mini swatch pair, current theme label and CHEVRON_DOWN; label/help and
   `has_popup`/`expanded`) and `settings-accent-row` ("Color de acento") with
   `settings-accent-dropdown` (same shape, 18 px accent dot + current accent
   label). Clicking a trigger toggles its menu flag (`theme_menu_open` /
   `accent_menu_open`, session-only) and closes the other; `view.rs` mounts a
   transparent full-window `settings-dropdown-dismiss` layer plus the anchored
   menu at the window root so the settings scroll cannot clip it
   (`theme-dropdown-menu` / `accent-dropdown-menu`, 292/252 px, radius 16,
   opaque `panel`, hairline, shadow). Theme options keep their keys
   `theme-mono`, `theme-color`, `theme-emerald`, `theme-sunset`,
   `theme-violet`, `theme-cobalt`, `theme-gray` (42 px rows: mini swatch pair,
   label, description, check); accent options keep `accent-terracota`,
   `accent-cobre`, `accent-cayena`, `accent-azafran`, `accent-oliva`,
   `accent-vino`, `accent-cobalto`, `accent-gris` (38 px rows: 18 px dot,
   label, check). Selecting sets the theme/accent live and closes the menu;
   outside click closes via the dismiss layer. Below the rows sits the live
   `theme-preview` card (140 px high, 12 px inner padding) combining the
   reduced warm Rune aurora, glass chip (blurred only when `experimental_glass`
   is on), vector curve, flat brand mark and token-coloured sample controls
   reflecting the selected accent. Selecting an accent updates buttons,
   indicators, cart count, badges, focus and the preview instantly. When
   non-default, a trailing "Restablecer tema" row (`settings-reset-theme`
   pill) resets Carbón/Terracota accent/Sistema/motion with the info toast
   "Tema restablecido".
2. **Mapa** (`settings-map-card`): rows "Estilo del mapa" 4-way track (Mínimo /
   Oscuro / Calles / OpenStreetMap, 440 px); for Courier admin only "Seguir a
   los couriers" 2-way track (340 px), "Opciones del mapa" disclosure pill
   (`settings-map-advanced`) revealing "Vista inicial" (Amplia / Barrio /
   Cercana, 330 px) and "Actualizar posiciones" (5 s / 8 s / 20 s / Solo con
   Actualizar, 440 px); then "Tu ubicación" row (current label +
   Cambiar/Definir action opening the location modal). Radio semantics and
   `settings-map-*` keys.
3. **Rendimiento** (`settings-renderer-card`): "Motor gráfico" row (Automático /
   Solo CPU track, 240 px; `settings-render-auto` / `settings-render-cpu`)
   toggling `State::renderer_mode`; persisted `renderer=auto|cpu`, read before
   launch (`CpuFirst::Auto` / `CpuFirst::Only`). "Renderizado actual" row shows
   live `Cx::gpu_adapter_info()`: `None` → "CPU (sin GPU)",
   `DeviceType::Cpu` → "GPU software · …", hardware → "GPU · …". Description
   notes the restart requirement.
4. **Actualizaciones** (`settings-update-card`): rows current `v{version}`
   (`settings-update-current`), status + Buscar/Reiniciar
   (`settings-update-status-row`), progress bar/error when present, and
   "Actualizaciones automáticas" switch (`settings-auto-update`) with
   "Al iniciar y cada 6 horas; solo versiones firmadas.".
5. **Seguridad** (`settings-security-card`): "Passkeys y seguridad" row +
   Abrir (browser passkey management when supported, honest unavailable copy
   otherwise).
6. **Perfil** (`settings-profile-card`): "Cuenta" row (identity + Salir/Cambiar)
   and "Introducción" row + Ver.
7. **Sesión** (`settings-session-card`): rows Restablecer filtros / Limpiar
   carrito / Restablecer preferencias / Borrar datos de sesión with one-line
   descriptions; pills disable when a no-op. **Reset confirmations**:
   "Restablecer preferencias" and "Borrar datos de sesión" open a 440 px
   confirmation dialog (`settings-reset-dialog`) with Cancelar + destructive
   action; focus starts on Cancelar; Escape/outside click cancels; destructive
   action resets state, clears persisted prefs where applicable and shows an
   info toast. Reset preferencias restores Space Grotesk, Carbón, Terracota
   accent, Sistema and motion defaults immediately.
8. **Atajos** (`settings-shortcuts-card`): rows Buscar y comandos (Ctrl K),
   Cerrar ventanas (Esc), Navegar (Tab), Activar (Enter), each with one-line
   description and keycaps.
9. **Datos** (`settings-data-card`): rows Catálogo (Cliente only, counts), Mapa
   (layer attribution), Versión (`v{version} · Rune`), Licencia
   ("MIT + NOTICE · código disponible"), then the credits line pointing to
   `ACKNOWLEDGEMENTS.md` / `THIRD_PARTY_NOTICES.md`.

#### Font picker modal
`settings-font-open` opens `settings-font-scrim` / `settings-font-dialog`
(radius 26 `DIALOG_RADIUS`, 560 px wide, height `clamp(window_h - 40, 360, 620)`):
title "Fuente de la
interfaz" + "Actual: {family}" + Cerrar (`settings-font-close`), autofocused
search input `settings-font-search`, a current-font **variants strip**
(`settings-font-variants`: one chip per weight rendered at that weight, e.g.
Space Grotesk `Light · Regular · Medium · SemiBold · Bold`; caption notes the
weights are chosen automatically by each text style), scrollable list
`settings-font-list`, and footer with match count + `settings-font-default`
("Usar Space Grotesk", disabled at default). Each row `settings-font-option-N` is a
radio row showing the family name, right-side metadata ("Incluida · N
variantes" for bundled Space Grotesk / OpenMono / Inter, or "Sistema · N
variantes" / "Sistema · Mono · N variantes" for installed system families from
`rune::text::installed_families()`), and a check on the active family. Rows are
deduplicated case-insensitively, bundled families first, then installed fonts
sorted. Choosing a row calls
`Tx::set_font_families(css_family(name), css_family(name))`, closes the modal,
and persists `font_family=<hex>` in prefs; startup reads it before building
Rune and passes the CSS-quoted family to both `AppSpec::families` slots so the
first frame already uses it. Default is Space Grotesk (`DEFAULT_FONT_FAMILY`).
"Restablecer preferencias" and the modal's default button restore
Space Grotesk and apply it immediately; all available family weights are used
automatically per text style (body Regular, labels Medium, titles
SemiBold/Bold).

### Role panels (Negocio, Courier admin)
- **Negocio**: merchant screens share `src/merchant_ui.rs`: 22 px page rhythm,
  16 px / radius 16 tonal cards, 22/700 page titles with one header per page,
  quieter section bars, `STAT` KPI values, 44 px primary / 38 px secondary
  buttons, 42 px inputs, 34 px icon buttons, 24 px semantic status chips and
  hairline dividers; accent stays limited to primary CTA, selection, active state
  and focus. Signed-in Negocio accounts create their own business first
  (`business-setup`, two-column 980 px layout: identity card + real lat/lng or
  Nominatim `business-geocode` location card with interactive map and
  `business-create`); cloud businesses save their real location via
  `business.update`. The map drags live with incremental missing-tile prefetch,
  +/− zoom, Ctrl+scroll zoom and click/tap pick into lat/lng fields; a single
  focus marker remains. Only the signed-in owner can manage a business; the
  management profile uses owned product IDs for orders and analytics, and
  public catalog entries/legacy business selections never grant access. Wired
  sections match the web/mobile merchant console: Panel, Pedidos, Productos,
  Promociones, Clientes, Horario, Ubicaciones, Equipo, Analíticas, Ajustes.
  Panel: business identity and status banner, a short `negocio-priorities`
  list linking to pending orders, paused orders and an empty local catalog
  only when those states apply, 4 KPI tiles and a responsive catalog/orders
  workspace split. Pedidos: stage tabs
  (`mbiz-order-tab-*`), unified local/cloud order cards with meta chips,
  4-column stage stepper, line prices and `mbiz-order-advance-*` action.
  Productos: page header, catalog category card, local category manager
  (`merchant-category-manager`), search by name/category/SKU, 24 owned products
  per page, product cards with meta chips and action footer, product modal with
  grouped sections/scroll body (SKU, inventory tracking, stock, featured,
  availability); sold-out tracked products stay out of the public runtime
  catalog while visible in Negocio. Promociones (`merchant-promos-scroll`): card
  grid with code, kind, value, minimum, status chip and action footer plus CRUD
  modal (`merchant-promo-form`). Clientes: header, KPI grid, rating hero card
  (`mbiz-reviews-card`) and order list. Horario (`merchant-hours-scroll`):
  weekly schedule card with 7 divider-separated rows, open toggle
  (`hours-toggle-*`), time range and edit modal (`merchant-hours-form`).
  Ubicaciones (`merchant-locations-scroll`): cover/profile card with metadata
  grid, pause/resume (`business-pause-toggle`), edit modal
  (`merchant-business-form`) and map card. Equipo (`merchant-team-scroll`):
  initials-avatar member cards with roles, status chip, toggle/remove and add
  modal (`merchant-team-form`). Analíticas (`merchant-analytics-scroll`): KPI
  grid and ranked top-products card with revenue bars. Signed-in accounts load
  real business data from the LUMON API (`business.myBusinesses`,
  `business.settings`, `business.staff`, `products.list`,
  `products.merchantCategories`, `promotions.list`, `reviews.listForBusiness`,
  `orders.queue`); local fallback data remains for headless/offline mode. API
  image URLs are fetched off-thread into `Photos::remote`; maps use the shared
  tile layer around `location::map_focus` with Web Mercator projection and the
  bundled Limón raster only as offline/headless fallback.
- **Courier admin**: agency is bound to the signed-in Courier admin account
  (`agency::bind_owner`; another account starts a clean agency) with an editable
  agency name (`agency-rename-form`, synced to the Fleet Node's public fleet
  profile so couriers see who they registered with). Wired sections: Panel
  (`nav-0`), Couriers (`nav-1`), Entregas (`nav-2`), Invitaciones (`nav-3`),
  Incidentes (`nav-4`), Reportes (`nav-5`), Administración (`nav-6`) and Ajustes
  (`nav-7`). Panel (`agency-scroll`) shows only real Fleet Node metrics: 4 KPI
  tiles (Couriers vinculados, En turno, Ubicaciones vigentes, Incidentes
  abiertos), a priority row with permission-gated links from connection to
  Administración and availability to Couriers, a courier picker, then a
  **side-by-side map/detail layout**: map
  column (grow 1.6, min 440; "Couriers en el mapa" section bar with live/last
  signal counts, the live map, trail + markers + legend + attribution caption)
  beside the selected-courier detail column (grow 1, min 320; "Courier
  seleccionado" section bar and node courier detail with shift/session/device
  facts, explicit member `ID`, and shared profile facts (cédula, plate,
  vehicle/contact, zone, metrics) when the courier opted in, plus trail status.
  Roster cards show the shared name, short member ID, plate and cédula summary
  (falling back to `Courier <id>` when no profile is shared). Map
  section/pins require `ViewFleetMap`; courier detail requires `ViewRoster`.
  No manual add, no sample fleet and no invented metrics exist in product
  builds. Without a configured node the view shows an honest "Sin servicio" /
  "Solo datos locales" empty state. Entregas: session express deliveries, KPIs
  and tracking action.
  - **Fleet console (`src/agency_ops.rs`, `src/fleet_node/`, Courier admin only)**:
    uses the shared `merchant_ui` primitives (22 px page rhythm, 16 px radius
    16 tonal cards, hairline borders, soft floating shadows, `toggle_switch`/`toggle_row`
    for admin settings). Non-technical admins enable the service with one click
    ("Activar servicio"): the desktop fetches issuer metadata from the LUMON
    API, provisions a local Fleet Node sidecar (admin token, tenant ids,
    loopback port, SQLite path) in the user config dir, persists
    `fleet-node.json`, waits for `/healthz`, auto-starts on launch, and connects.
    The managed node defaults to **OpenTunnel** transport (profile `default`,
    route `fleet`) and its invite QR carries the node's public origin. Developer
    overrides `LUMON_FLEET_NODE_URL` + `LUMON_FLEET_ADMIN_TOKEN` remain
    supported. Without a node, badges read "Sin servicio" / "Solo datos
    locales" and no connection or local metrics are faked. With a node, REST
    admin endpoints (`couriers`, `metrics`, `incidents`, `invites`, `audit`,
    `profile`, `couriers/{id}/trail`, `events`, retention) run on background
    worker threads plus WebSocket `/fleet/v1/admin/live` authenticated by
    `Authorization: Bearer` (never token in URL), with honest
    connecting/online/reconnecting/error states and reconnection. Roster/map/detail
    use node couriers and metrics from couriers linked through real invites;
    stale GPS (>120 s) or disconnected positions are marked "Sin señal" with
    their timestamp and never drawn as live pins or presented as current. Live
    markers carry a shared descriptor + legend; the selected courier's rolling
    ten-minute GPS trail is fetched from the node and decimated to ≤120 inert
    trail dots (head accent 95%), and the node keeps/purges only the last ten
    minutes. Couriers share an optional profile from mobile
    (`PUT /fleet/v1/me/profile`); the admin publishes/updates the agency/fleet
    profile (`PUT /fleet/v1/admin/profile`). Selected pills use `accent_soft`
    fill + `accent_text` label + hairline border.
  - **Invitaciones** (`agency-invites-scroll`): node-only real one-time invites.
    `Nueva invitación` calls `POST /admin/invites` and renders the returned
    `qrModules` as a real Rune module grid (`agency-invite-qr`, tokenized
    `text`/`panel` blocks inside a hairline surface) with a one-time warning
    (`agency-invite-one-time-warning`), phone-app instruction (authenticated
    Lumon mobile session scans the QR or enters the code), "Copiar enlace"
    (`agency-invite-copy-link`), "Copiar código" (`agency-invite-copy-token`)
    and "Descartar token" (`agency-invite-dismiss`). The token/QR live only in
    memory (never persisted/logged). A read-only invite detail sheet
    (`agency-invite-detail`) shows status, created/expiry, consumption/member,
    revocation and creator metadata; revoke/delete require a confirmation with a
    reason and never show the token. Active couriers can be revoked via the
    shared confirmation modal (`agency-confirm-form`), which calls the node's
    courier revoke (`POST /fleet/v1/admin/couriers/{id}/revoke`, also reachable
    through `PATCH` with `status: "revoked"`): revoke membership, devices and
    sessions and end the active shift. Revoked couriers stay visible in the
    roster and picker with a permanent delete action
    (`POST /fleet/v1/admin/couriers/{id}/delete`), confirmed with a reason; it
    removes the member, devices, sessions, shifts, location trail and shared
    profile while preserving incidents (detached) and audit, and allows a fresh
    invitation to re-link the same courier.
    Without a Fleet Node the panel shows "Sin servicio" with no local
    pre-invitation form; references stay ≤40 chars and reject email/phone-looking
    values.
  - **Incidentes** (`agency-incidents-scroll`): local fallback triage Open →
    Review → Resolved; in node mode cards come from node incidents, filters map
    to node statuses, creation posts an incident create request (optional
    member), and triage uses `PATCH /admin/incidents/{id}` (acknowledge /
    in_progress / resolve modal reason / dismiss / reopen) with strict node
    transitions. Opening an incident shows a read-only consult sheet
    (`agency-incident-detail`) with summary, severity/status, description,
    location/place facts (no desktop-invented GPS), timeline (created/updated/
    resolved) and management actions (start/resolve/reopen) without leaving the
    detail. No location/GPS/attachments are added from desktop. Modal keys
    (`agency-incident-form`, `agency-incident-resolve-form`) and filter keys are
    preserved.
  - **Reportes** (`agency-reports-scroll`): an LUMON order/delivery KPI card
    ("Pedidos y entregas LUMON") attributed to active Fleet shift windows and
    fetched from LUMON Core with the signed-in bearer token (last 30 days):
    completed/active/cancelled deliveries, offers received·accepted, acceptance
    rate, accept→pickup, pickup→delivery, average total and customer rating;
    when Core is unreachable the card shows unavailable/error copy, never
    invented numbers. Below it, three tonal CSV cards (`agency-report-fleet`,
    `agency-report-incidents`, `agency-report-audit`) with real row counts
    ("1 fila"/"N filas"), column summaries matching the active CSV header,
    notes and "Copiar CSV" (`agency-report-*-copy`) via `tx.copy`; no file
    dialog, disk write or upload. Every cell is quoted, quotes doubled, and
    cells starting after leading Unicode whitespace with `=`, `+`, `-`, `@`, tab
    or CR are prefixed with `'`. Fleet CSV never includes lat/lng. When a node
    is connected it replicates structured report events and metrics snapshots
    to LUMON Core through an outbox with acknowledgement and bounded retry
    (default 90-day retention, configurable); the desktop's CSV copy does not
    include the GPS trail.
  - **Administración** (`agency-admin-scroll`, simplified with disclosures):
    page header "Administración" + status badges. (1) **Servicio de tu agencia**
    card (`agency-node-card`): status copy, "Comprobar conexión" (`agency-node-check`)
    or "Activar servicio"/"Reintentar conexión" with one-click managed setup,
    and an inline diagnostics disclosure (service/backend/storage/counts/
    last-sync/error + diagnostic summary). (2) **Privacidad y datos** card
    (`agency-retention-card`): last cleanup line, selected-scope count,
    "Limpiar datos vencidos…" (`agency-retention-apply`) opening a confirmation
    with an optional reason, and an "Elegir qué se limpia" / "Cambiar tiempos y
    qué se limpia" disclosure containing local retention presets (when in local
    mode) and toggle-switched `agency-retention-scope-*` datasets; applying
    deletes the selected retained data immediately via scoped fleet-node
    retention or local policy. (3) **Actividad reciente** card
    (`agency-audit-card`): count chip, privacy hint (no locations, tokens,
    credentials or documents), the three most recent events, and "Ver toda la
    actividad (N)" opening a **virtualized audit list** (`agency-audit-list`,
    `virtual_rows` with fixed row stride and `growth` inside
    `agency-audit-viewport`) for both node and local audit. (4) **Más opciones**
    card (`agency-advanced-card`): a disclosure that reveals the session-only
    role preview (`role_view`, owner-only pills, wrapped permission matrix).
    Denied states are explicit keyed rows and `can(role, action)` guards actions
    in Rust.
  - **Permission preview**: `role_view` is session-only and resets to Propietario
    on sign-in/sign-out, profile switch, Ajustes session clear and owner
    rebinding; it is not persisted and never replaces real OS security. Map
    section/pins require `ViewFleetMap`, courier detail `ViewRoster`, mutations
    `ManageCouriers`/`ManageAgency`/`ManageInvites`/`ManageIncidents`, reports
    `Export*`, audit `ReadAudit`, diagnostics `RunDiagnostics`, retention
    `ApplyRetention`/`RetentionPolicy`, and `open_rename`/retention/diagnostics/
    audit are guarded by the same `can()` matrix.
  - **Fleet modals** (`agency-invite-form` 440, `agency-incident-form` 540,
    `agency-incident-resolve-form` 480, `agency-confirm-form` 460, invite and
    incident detail sheets): centered on `t.scrim`, radius 20, hairline,
    `role("dialog")`, `.modal_tx(true, …)`, Escape and X/Cancelar; outside click
    closes, inside never closes. QR/token content exists only in the in-memory
    created-invite card and is cleared on dismiss/sign-out/session clear.

## 6. Layering and depth

- **Tonal ladder + warm matte depth**: canvas < panel (+1) < control (+2) <
  control_strong (+3) < accent. Cards, chips, inputs and row tiles sit on
  `control`/`panel`; hover/selected use `hover`/`press` overlays or step to
  `control_strong`; photo overlays and popovers use `panel` + `panel_border`.
  Opaque panels/cards and matte surfaces carry soft warm-black `theme::shadow(t)`
  (no plastic gloss, colored halo or accent glow on buttons, badges, toggles,
  selected chips or theme swatches); modal scrims and the theme-preview/lab
  glass chip (only when `experimental_glass` is on) may use `BackdropBlur`;
  keycaps are warm matte with hairline (the titlebar Ctrl K keycap is flat).
  Never blur or glass over text/data inside a panel.
- **Photo layers (bottom → top)**: image/skeleton → bottom scrim (`panel` 55% →
  22% → 0%, plus subtle top scrims on cards) → non-interactive caption/pills →
  interactive overlays (heart, quick-add/options). A saved heart and direct
  quick-add use selected accent fill; the options quick-add circle is
  translucent dark with token ink. Decorative scrims, washes and ambient bands
  are `.inert()` so they never steal pointer events.
- **Overlay order (bottom → top)**: workspace (titlebar + sidebar + panels) →
  pinned notifications popover → product window → checkout → location →
  tracking → onboarding → command palette → toasts; Fleet modals and settings
  reset confirmation participate on the modal layer before the palette. New
  dialogs slot in before the palette; the palette is always above other dialogs;
  toasts are always last. Each dialog covers the full window with `t.scrim` and
  carries `.modal_tx(true, …)`.
- **Inside a card**: content column first; absolute overlays last (later siblings
  paint above). Overlay offsets are constants derived from card size — never
  eyeballed.
- **Fixed chrome**: titlebar drag region never blocks buttons
  (`no_window_drag()`); `.help()` tooltips render above panels.

## 7. Personalization

- **Three axes, immediate effect**: `ThemeStyle` (Carbón default `Mono`, Crema
  `Color`, Matcha `Emerald`, Terracota `Sunset`, Café `Violet`; stable variants,
  option keys and cycle, aliases `carbon|crema|matcha|oliva|terracota|cafe`) ×
  `Appearance` (Sistema / Claro / Oscuro) × `AccentStyle` (Terracota default,
  Cobre, Cayena, Azafrán, Oliva, Vino; see §2.3).
  Changeable from Ajustes → Tema, the onboarding sheet, the command palette
  (theme/appearance cycle + `Usar acento <label>` actions) and persisted locally
  (`persistence.rs` stores theme, `accent=<key>`, appearance, motion, map
  layer/detail/auto-fit/sync, user-entered location, sort, favorites,
  `onboarding_seen`, local merchant products, agency name, local Fleet console
  records and `auto_update`). Legacy manual courier and sample
  fleet keys are ignored on load: real couriers come only from the Fleet Node.
  The local Fleet console persists legacy invites, incidents, audit events,
  retention policy, manual retention scope toggles, diagnostics timestamp and id
  sequences (`agency_invite*`, `agency_incident*`, `agency_audit*`,
  `agency_retention`, `agency_retention_scope`, `agency_diagnostics`) with
  per-record sanitization, 7–365 retention clamping and local caps (64 invites,
  128 incidents, 256 audit events, keeping newest on overflow). Fleet Node data
  (`State.fleet`) is session-only; clear-text invite tokens/QR stay in memory
  (never persisted/logged). For a one-click managed local node, the generated
  admin token/tenant ids live in the user config dir (`fleet-node.json`, outside
  the repo and prefs); env-supplied remote tokens stay in memory. `role_view`,
  filters, drafts, open modals and the transient clock are session-only.
  Switching never reloads the window or resets the section. Interactive
  auth/connection state lives in `cloud.rs`; bearer tokens stay in the config
  directory, never in the repo or docs.
- **Favorites** are real state: heart on each product photo and in the product
  window adds/removes `State.favorites`; the Favoritos nav item shows the count
  badge; the panel lists saved product cards with a HEART 34 empty state ("Sin
  favoritos todavía" + how to save). Duplicate favorites are impossible.
  Session-local until a backend exists.
- **Picks ("Para ti")** derive from favorites and placed orders, with remaining
  slots falling back to the two largest real categories; the personalized
  heading appears only when that history exists and its caption names the
  history that actually exists. Without history the row switches to "Descubre
  productos" / "Del catálogo completo." and is seeded from the same fallback —
  never invented taste profiles or fake "porque te gustó…" reasons.
- **Profile** chip (and Ajustes) cycles Cliente → Courier admin → Negocio in
  pre-auth/headless scenes; interactive launches require an authenticated
  account. Signing in or registering binds the session to one role (Cliente,
  Courier admin or Negocio), and profile/theme changes reset section selection,
  left tab, search and draft. Never mix content between profiles.
- **Accounts and verification** — centered split auth dialog (`auth-dialog`,
  840 px, radius 26 `DIALOG_RADIUS`, panel + hairline, no outside dismiss) with Inicia sesión /
  Crea tu cuenta / Verifica tu correo states. A 256 px brand rail
  (`auth-brand-rail`: canvas surface, clipped linear accent wash, Beacon, LUMON
  wordmark, "Tu barrio es un mundo." and the dynamic version line) sits on the
  left; the right form column (`auth-panel`) has a fixed header, a scrollable
  body (`auth-form-scroll`) and a pinned footer (`auth-actions`). The footer
  carries the primary/secondary actions and, **always below the email/password
  fields and actions**, the "O continúa con" provider row (`auth-social`: Google
  `auth-google`, Apple `auth-apple`, Passkey `auth-passkey` as equal
  text-only buttons; `signin-cloud` scene) — never above the form. Interactive
  launches connect to the LUMON API for Better Auth email/password sign-in,
  registration (four-part legal name `auth-name` / `auth-middle-name` /
  `auth-last-name` / `auth-second-last-name`, email + cédula `auth-cedula`
  in one two-column row, 12-character password + confirmation with independent
  Mostrar/Ocultar reveal toggles built on `.secure().revealed(…)`, segmented
  role selector `auth-role-cliente` / `auth-role-courier` /
  `auth-role-negocio`, age `auth-age`, terms `auth-terms` and data-privacy
  `auth-privacy` check rows), 6-digit email verification (`auth-code`, resend;
  `auth-back` in the header) and bearer session storage. Shared validation lives
  in `src/auth_validate.rs` and mirrors the API contract (delegated-TLD email,
  personal cédula, four-part legal name, 12-character password).
- **Business profiles (Negocio and Courier admin)** — choosing
  `auth-role-negocio` or `auth-role-courier` reveals the required
  `auth-business` verification block before the consent rows; `auth-role-cliente`
  hides it. Negocio asks for Razón social (`auth-business-name`), Cédula
  jurídica (`auth-business-tax-id`), Teléfono (`auth-business-phone`) and
  Dirección comercial (`auth-business-address`); Courier admin asks for Nombre
  de la agencia (`auth-agency-name`), Cédula jurídica (`auth-agency-tax-id`),
  Teléfono (`auth-agency-phone`) and Zona de cobertura (`auth-agency-coverage`).
  Both require the `auth-verify` consent ("Autorizo la verificación para el
  contrato de mi negocio/agencia"); switching role clears that consent.
  Validation (`valid_legal_id`, `valid_phone`, `valid_org_name`,
  `valid_place`) applies to local and cloud sign-up, and the Verify screen
  repeats that the business data will also be verified for the contract. On
  account creation the details are recorded as pending in
  `contract-requests.txt` (local store and cloud hand-off) until the API
  exposes contract fields. Apple/Passkey return through
  `pymeshub://auth/desktop?ticket=…` to a one-time, attempt-bound ticket
  exchange that yields the same bearer session. The app registers the `pymeshub`
  scheme per user at launch (Windows HKCU) so browser returns reach the running
  instance. Signed-in accounts get **Passkeys y seguridad** in the account menu
  (`account-passkeys`), in Ajustes → Seguridad, to open the browser passkey
  creation/management page. Account popover shows the server connection status.
  Headless snapshots/scripts and unit tests keep the deterministic local account
  store (`auth.rs`): PBKDF2-HMAC-SHA-256 digests, local outbox preview,
  `session.txt`. Sign out clears protected UI/session data, the stored bearer and
  returns to auth.
- **Session reset** ("Borrar datos de sesión", destructive row) requires the
  explicit confirmation dialog, clears cart, favorites, orders, recent,
  searches, notifications, chat, open modals and toasts, resets `role_view`,
  clears in-memory Fleet secrets and confirms with an info toast — never a
  silent clear.
- **Onboarding** is the first-run personalization moment; skipping sets
  `onboarding_seen`, and the sheet stays reachable from Ajustes and the palette.

## 8. Iconography

- Source: `src/icons.rs` only — inline SVG, 24×24 viewBox, `stroke-width 1.75`,
  round caps/joins, `currentColor`. No icon library, no emoji, no filled cartoon
  icons, no brand logos, no mixed sets. `BEACON` is the only filled glyph and is
  never stroked or rotated.
- **Allowed icons** (constants end in `_ICON`): SIDEBAR, HOME, ORDERS, PRODUCTS,
  CUSTOMERS, SETTINGS, USER, CHEVRON_RIGHT, CHEVRON_LEFT, CHEVRON_DOWN, CHAT,
  SEARCH, MAP_PIN, ACTIVITY, STORE, X, BAG, MINUS, PLUS, CHECK, HEART, STAR,
  CLOCK, ARROW_RIGHT, ARROW_UP_DOWN, LOCATE, TRASH, BANKNOTE, CREDIT_CARD, TRUCK,
  BELL, COMMAND, TAG, INFO, ALERT, REPEAT, CHECK_CIRCLE, COPY, WALLET, SHIELD,
  SLIDERS, SUN, MOON, MONITOR, PALETTE, LAYERS, COMPASS, FILTER, SHARE, DOWNLOAD,
  LOCK, MAIL, PHONE, MESSAGE, SEND, EDIT, EYE, BOOKMARK, FLAME, GIFT, PERCENT,
  BOLT,
  CHEVRONS_RIGHT, USER_PLUS, LOADER, GRID, LIST, PIN, GLOBE. Need another? Add it
  to `icons.rs` first; never inline a second set.
- **Sizes**: 11–13 inside chips, pills, badges, toasts and notifications; 14–15
  in buttons, rows, cards and titlebar capsules; 16–18 in nav, inputs and
  section headers; 26–36 for empty-state glyphs; 44 for the Beacon placeholder;
  flat theme-tinted Beacon mark in sidebar/titlebar/onboarding/auth. Default
  stroke 1.75; never above 20 in normal UI.
- **Colour**: inherited from tokens — `text_secondary` neutral, `accent_text`
  active/leading, `on_accent` on accent fills (including a saved heart),
  selected `accent` (default Terracota) for direct quick-add and selected dots,
  `warning` for the rating star, semantic colour inside status circles. Map
  markers use the §5 descriptor exception.
- Icon-only buttons (heart, quick-add, clear, close, bell, toggle, stepper, map
  pins) always carry `.label()` and `.help()`; every other icon pairs with text.
  No coloured icon bubbles except semantic status circles (toast 22, notification
  26, KPI 26, feature/settings tiles 34–40).

## 9. Motion (60 fps ambient, display-refresh interaction)

- `interactive(el)` = `motion::SNAPPY` + press tween 0.05 s in / 0.09 s out
  (ease-out). Fast press feedback ≤ 90 ms on every control.
- Hover feedback is colour/overlay only (`hover`, `hover_fill`, `hover_border`) -
  no delayed hover tweens, no `press_scale` on rows or cards, no layout springs
  on product, category, explore, pick or business grids. The landing cover is
  the exception: it uses pointer-reactive `Live` parallax, one-shot entrance
  choreography and short hover/press scale springs as documented in 1.1.
- Mounts use `Transition::opacity()` with 0.12–0.18 s ease-out: toasts and
  notifications 0.16/0.12, `panel-right` 0.18/0.12, left-tab content 0.16/0.12.
  Dialog mounting is instant once opaque.
- Loops: photo skeleton = 100 px shimmer sweep; onboarding header band has
  the reduced warm Rune aurora + accent wash/vector contours with no radial
  glow or conic sheen; the landing aurora tracks the pointer, landing glow
  loops honor Reduce Motion and the wordmark has no text shadow; the selected
  live Fleet marker halo breathes (`LoopSpec::opacity`); the unread
  notification badge pulses gently. The hero uses a still or slowly drifting
  reduced warm Rune aurora wash under a panel-tone veil; no contours, glints,
  divider, conic sheen, metal rim or map shimmer/zone ring. Every loop settles
  under Reduce Motion.
- Frame pacing: ambient animation caps at `AMBIENT_FPS = 60.0` and unfocused
  windows at `UNFOCUSED_FPS = 15.0`; Rune steered pacing lifts the cap for
  pointer/wheel/key/touch input so scroll, navigation and interaction follow
  display refresh (120 Hz on 120 Hz panels, 60 Hz on 60 Hz panels). Two shaders
  are active/prewarmed (`rune_fx::shader_specs()` returns 2 specs): the warm
  `aurora` and the location-gate `liquid_glass` surface; metal/holo/plastic
  entry points are passthroughs and add no shader pass. The developer HUD
  reports `diagnostics::live_fps()` and
  Ajustes → Desarrollador lists `Ritmo de cuadros` `60 fps · 120 Hz · 15 Hz`.
- Order confirmation: one-shot success pop (0.34 s) inside a one-shot ring
  (0.9 s, ends at opacity 0).
- Update transition (`src/transition.rs`): one-shot 1.7 s WGSL prismatic
  refraction wave over the newly composed frame, only when the user accepts a
  verified prepared update; navigation, profile switch, storefront, theme and
  appearance changes never mask. Reduce Motion uses an instant cut.
- Sidebar collapse is instant (width → 0 with `clip_x`); no spring. Rune honours
  Reduce Motion; never rely on animation alone to convey state.

## 10. Copy and tone

- Spanish (Costa Rica), sentence case, concrete operational verbs: "Agregar al
  carrito", "Recoger en el local", "Volver a pedir", "Usar esta ubicación", "Ver
  seguimiento", "Limpiar filtros", "Elegir qué se limpia".
- Prices in CRC with `₡` and dot thousands (`₡1.600`, `₡22.000`, `₡1.500`,
  `₡150`); decimals use the Costa Rican comma (`5,0`, `1,2 km`). Counts use
  correct singular/plural ("1 producto", "25 categorías", "0 couriers").
- Fees: delivery flat **₡1.500** (desktop local orders), fixed platform service
  fee **₡150** per order (IVA included); pickup has no delivery fee. Disclose
  that desktop local checkout is a session-local flow (no real payment or
  dispatch) and card payment is "Próximamente".
- Honest labels only: "Solo lectura", "Próximamente", "Guardado en esta sesión",
  "Sin dirección registrada", "Sin señal", "Sin servicio", "Solo datos
  locales", "Nuevo" for zero reviews. Empty states say what will appear and how
  to act — never filler content.
- No hype or AI-magic copy ("10x", "mágico", "revolucionario", "potenciado por
  IA"), no exclamation marks except the real confirmation "¡Pedido confirmado!",
  no English UI strings. License copy reads "MIT + NOTICE · código disponible"
  (source-available), never "open source".

## 11. Accessibility

- **Roles**: `.role("button")` on every pressable surface (including cards);
  `.role("dialog")` + `.label(...)` on product, checkout, location, tracking,
  onboarding, command palette, notifications popover, settings reset
  confirmation and the Fleet modals/detail sheets (`agency-invite-form`,
  `agency-incident-form`, `agency-incident-resolve-form`, `agency-confirm-form`,
  `agency-invite-detail`, `agency-incident-detail`); `.role("status")` on toasts
  and the chat status pill; `.role("tab")` on left tabs; `.role("radio")` on the
  map settings segmented tracks, accent pills, Fleet incident filters,
  severity/category/courier pickers, role preview pills and retention/theme
  pills; `.role("group")` + label on live maps. `.checked()` reflects selection
  on every pill/tile/option/toggle (categories, sort, business filter,
  favorites, theme, appearance, accent, map layer/detail/follow/sync, location,
  options, password reveal, Fleet role/filter/severity/category/preset pills).
  Fleet permission denials are
  explicit keyed states (`agency-invites-denied`, `agency-incidents-denied`,
  `agency-roster-denied`, `agency-report-*-denied`, `agency-node-denied`,
  `agency-retention-denied`, `agency-audit-denied`) with explanatory copy, never
  silently disabled dead controls.
- **Labels**: every control has `.label(...)` with context — "Guardar en
  favoritos" / "Quitar de favoritos", "Agregar {producto} al carrito" / "Elegir
  opciones de {producto}", "Limpiar búsqueda", "Cambiar ubicación, actual:
  {ubicación}", "Carrito, {n} artículos", "Avisos, {n} sin leer", "Quitar
  {producto}", "Mostrar contraseña" / "Ocultar contraseña", map legend and
  marker labels. Text inputs are labelled; placeholders never replace labels.
- **Keyboard map**: `Ctrl/Cmd+K` toggles the command palette (closing clears the
  query); `Esc` closes the topmost dialog/popover; `Tab` moves focus across
  `.focusable(true)` controls; `Enter` activates the focused control; outside
  click closes a dialog, inside click never does. Destructive confirmations
  start focus on Cancelar.
- **Focus and inertness**: focus ring `t.focus`; input capsules use
  `focus_within_ring(1.5, 0.0, t.focus)`; visible in all theme x appearance
  combinations. Decorative layers are `.inert()`; the titlebar drag region never
  blocks buttons (`no_window_drag()`); tooltips use `.help()` and
  `.help_keys(["Ctrl", "K"])`.
- **Contrast**: `theme::contrast_tests` enforces WCAG AA on every theme ×
  appearance × accent (`every_accent_meets_contrast_across_themes_and_appearances`):
  text, text_secondary, accent_text and semantic tokens >= 4.5:1 on canvas,
  panel, panel_alt, control, control_strong, hero gradients and
  alpha-composited accent/status tints; on_accent >= 4.5:1 on accent, hover and
  press for each accent (including dark ink on Azafrán/Oliva dark); focus,
  accent, accent_indicator, accent_border and control_border >= 3:1. Never
  place `text_secondary` on `control_strong`; disabled text stays legible.
  Status is never encoded by colour alone - pair with icon, dot, label or
  border. Keep stable element keys; tests and automation depend on them.

## 12. Anti-generic checklist — what we never ship

- **Generic stock cards**: placeholder images, lorem copy, invented product
  names, or cards that ignore their job. Every card has the specified anatomy
  and real catalog/State data.
- **Pill spam**: more than one tonal metadata pill plus one semantic pill per
  row; wrapping every word in a capsule; decorative chips with no data.
- **Metallic/gamer gloss, liquid-metal orbs or rims, chrome/holo lettering,
  coloured button/panel/glow shadows (primary buttons, cart badge, toggles,
  selected chips, theme swatches); gradient text; neon/glow-heavy hero
  effects; glass over operational data; fire/plasma/CRT/electric arcs;
  decorative radial backgrounds outside the landing, onboarding band, hero
  wash and theme preview.**
- **Fake data**: fake stats, discounts, reviews, ratings, couriers, activity,
  order KPIs, stock urgency, countdowns, testimonials or "X personas viendo
  esto".
- **Dead controls**: no button that does nothing; card payment is visibly
  disabled with "Próximamente"; every other control mutates `State` or opens a
  real surface, and destructive actions are labelled, never hidden.
- **Mixed roles**: Cliente never sees merchant/courier content; Negocio and
  Courier admin never see the marketplace or chat; role switching never carries
  drafts or selection across shells.
- **Zero-product categories or empty sections without an honest empty state**:
  categories always derive from products; empty orders, favorites, notifications,
  search results and couriers explain what will appear and how to act.
- **Default framework look**: unstyled inputs, default blue links, native
  checkboxes, default spinners, generic system buttons or unstyled dialogs.
- **Mixed or borrowed visuals**: emoji icons, mixed icon libraries, filled
  cartoon icons, 3D illustrations outside the branded landing cover, robot
  mascots, heavy drop shadows on data cards, whole-row `press_scale`, delayed
  hover tweens, layout springs on large grids.
- **Fake personalization**: "Para ti" claims without history.
- **Unlabelled icon buttons; click-inside dismiss bugs; missing Escape.**
- **Hype or English copy**; prices without `₡` or dot thousands; stale
  zero-fee/zone-ring/Limón-only-map/hero-glow copy; missing map attribution;
  missing disabled/empty/loading/error states; hardcoded colours or new
  tokens/text styles/icons outside the lists above; calling the project
  "open source".

## 13. Verification

- Before claiming UI work done: `cargo test` (Rune `Runtime` tests with
  `#[cfg(test)]` scenes/fixtures across Carbón, Crema, Matcha, Terracota,
  Café, Cobalto and Gris — stable scene keys `mono-*`, `color-*`, `emerald-*`,
  `sunset-*`, `violet-*`, `cobalt-*`, `gray-*`; product, cart, payment, location, palette, chat, courier,
  merchant, favorites, settings, onboarding, storefront, explore, signin, and
  Fleet scenes). Production/dev binaries have no built-in scenes or demo
  catalog; the legacy perf script needs a catalog fixture or live cached
  catalog. Report any visual/perf check not run honestly.
- Manual checks: Ctrl/Cmd+K opens and filters; Esc closes each dialog; outside
  click closes and inside click does not; theme and appearance switch live in
  all seven styles; favorites persist in-session and badge; onboarding reopens
  from Ajustes; settings reset confirmations cancel safely and confirm
  destructively; password reveal toggles; map layer changes update tiles and
  attribution; every map shows its required attribution; Fleet Panel shows the
  map/detail side-by-side layout; Administration disclosures expand/collapse and
  audit virtualizes; version text comes from the crate version.
- Report any check you could not run. If code and this document disagree, fix one
  of them in the same change.

## 14. Warm matte Rune Craft and effects (v0.4)

Effects serve hierarchy and feedback, never decoration noise. The direction is
warm matte editorial food-marketplace: user-selectable accent (default
Terracota, §2.3) and warm surfaces across all seven palettes (Carbón default;
Crema, Matcha, Terracota, Café). `aurora_hue` uses `accent` in colour themes and
`control_border` in Carbón so its warm aurora stays calm. Two Rune shaders are
active (`rune_fx::shader_specs()` returns 2 specs): the warm `aurora` across
ambient surfaces and `liquid_glass` only on the location gate's floating
address box; both keep token-fill fallbacks, respect Reduce Motion and hold a
still resting pose. The layer is informed by
Rune's own principles (`PLAN.md`: "feel is the product", animation never runs
through view code, retained motion, GPU shader layers with deterministic time)
and expressive-design research (Material 3 Expressive: colour, shape, size,
motion, containment; Figma UI principles: hierarchy, consistency, feedback,
accessibility).

### 14.1 Shipped warm matte layer

- **`src/rune_fx.rs` + `src/fx/aurora.wgsl` + `src/fx/liquid_glass.wgsl`** -
  two active Rune `ElementShader` GPU passes, prewarmed after first frame by
  `App::prewarm_shaders` (`shader_specs()` returns 2 specs). `aurora` is a
  drifting theme mesh in linear light with two flowing silk ribbons, soft
  diagonal sheen, deterministic grain, optional `Live` pointer uniform and
  explicit output alpha; used at reduced warm intensity. Static call sites/
  callers under Reduce Motion omit the clock. Fallback is the element's own
  token fill/ink when shaders are unavailable (CPU painter or compile failure).
- **`src/fx/liquid_glass.wgsl`** - glossy warm liquid-glass pass used only by
  the floating address box on the location gate's full-window map
  (`rune_fx::liquid_glass_surface`). It mixes the theme `panel` base with two
  drifting caustic ribbons, a top gloss band, soft bottom reflection and a thin
  accent rim, rendered through theme tokens (warm, never chrome or metal); the
  clock attaches only when animated and not Reduce Motion, otherwise it keeps a
  still glossy pose. Fallback is the element's token fill.
- **Paused metallic entry points** - `plastic(element)`, `metal_frame(inner, …)`
  and `holo_text(inner, …)` are passthroughs returning the element unchanged
  (no wrapper, padding, shader, clock, rim or lettering gradient). The
  `liquid_metal` orb/spec code is removed. Existing
  `src/fx/liquid_metal.wgsl`, `metal_ring.wgsl`, `holo_text.wgsl` and
  `plastic.wgsl` files are unused and not compiled in.
- **`brand_orb` (name kept for callers)** - flat theme-tinted `BEACON` SVG icon
  drawn in `t.brand`; no circular background, orb, shader, shadow or animation.
  Used in sidebar/collapsed titlebar, landing/auth, onboarding, theme preview,
  lab tiles and other brand slots.
- **`aurora_hue`** - colour themes use `accent`; Carbón uses `control_border`
  so its aurora stays warm-grey/calm.
- **Ambient shell** - `app-aurora` (reduced warm full-window aurora behind the
  titlebar, sidebar and panels) gives the matte surfaces subtle warmth; the
  sidebar uses `panel` fill + right hairline and `panel_shell` uses opaque
  `canvas` fill + hairline + soft ambient shadow (no panel-glow wash).
- **Aurora fields** - landing cover (`landing-aurora`, pointer `Live`),
  onboarding header band (`onb-aurora` plus right wash/vector contours),
  home hero (reduced warm aurora under a panel-tone veil, no contours/glints/
  divider/metal rim), Ajustes theme preview (`theme-preview-aurora`) and the
  Experimental lab Aurora tile.
- **Matte surfaces and cards** - no coloured accent glow/halo or accent shadow
  on primary buttons, cart badge, toggles, selected chips, theme swatches or
  panels. Buttons are matte accent/token fills with warm ambient shadow; the
  titlebar Comandos/Avisos/Carrito capsules are flat opaque `control` fill +
  `panel_border` hairline (no shadow), the Ctrl K keycap is flat, and the
  command palette top line is a flat 1 px `panel_border` hairline. Product
  cards (`marketplace_ui`) are opaque `panel`, radius 18, with inset 6 px
  radius-10 photo, subtle warm scrims, 32 px glass heart (selected accent when
  saved), 32 px quick-add/options circle on the photo, and price/options meta
  below without a meta divider (see §5). Search is a 48 px flat matte `panel`
  capsule with hairline and no shadow. Business cards are opaque
  `panel` with ambient shadow; settings section cards, theme swatches, preview
  and pills are flat opaque `panel`/`control` with 1 px hairlines and **no
  drop shadow**, so the settings scroll viewport never clips a shadow and the
  borders stay crisp. Settings page scrolls with 32 px bottom padding. Offer cards are
  108 px high and pick cards 104 px high with opaque `panel`.
- **Sidebar + workspace hierarchy** - fixed sidebar composition (brand slot,
  nav, profile, version line) stays transparent over the canvas/root aurora
  (same tone as the surrounding shell, no fill/right divider), with
  `control_strong` active pill + 3 px `accent_indicator` rail, flat `brand_orb`
  mark, neutral avatar and accent active badge. The workspace `panel_shell`
  uses the subtly differentiated opaque `workspace` surface
  (`canvas.mix(panel, 0.55)`) with 1 px `panel_border` hairline, 22 px radius
  and soft ambient shadow; cards/controls use opaque `panel`. Settings cards
  are flat hairlines with no shadow.
- **Glass / blur** - `BackdropBlur` is reserved for modal/palette scrims
  (sigma 10) and the theme-preview/lab glass tile (`theme-preview-glass` and
  the Experimental Cristal preview) only while `experimental_glass` is on.
  Settings cards, popovers, panels, search, hero, product cards, keycaps and
  toasts are opaque/translucent matte fills without blur passes.
- **Hero composition** - reduced warm aurora (`hero-aurora`) under a panel
  veil (`hero-wash`), amber dot + "SELECCIÓN DEL BARRIO", DISPLAY 38/40 title,
  primary accent CTA "Ver producto →" (default Terracota) with `on_accent` ink,
  warm "Explorar" control, translucent `canvas` 62% price pill with hairline
  bottom-left over the photo, glass-style circular arrows (34 px, `canvas`
  58%), counter pill and dots with accent active dot. No contours, glints,
  divider, conic sheen or metal rim. With chat open omit
  photo/caption/secondary; the onboarding banner has no radial glow or conic
  sheen, and the landing wordmark has no text shadow (glow loops honor Reduce
  Motion).
- **Ecosystem primitives** - `src/ui.rs` carries icon caps on primary buttons,
  warm ambient shadows (no accent halos or glow), choice-pill dots, circled
  disclosure chevrons, accent-marked section headers, count chips, medallion
  empty states and radii (`CARD_RADIUS=18`, `POPOVER_RADIUS=20`,
  `DIALOG_RADIUS=26`, `CONTROL_RADIUS=12`). Accent-dependent controls resolve
  from the selected `AccentStyle` (default Terracota). `marketplace_ui`
  carries `chip_row` solid warm chips, `catalog_search`, product/business cards
  and `PRODUCT_CARD_*` constants;
  `merchant_ui` surfaces use continuous corners, warm ambient shadows, icon
  tile rings, status rails, metric value rails, medallion empty states,
  switches and opaque modal shells. Titlebar controls, notifications, command
  palette, toasts, account/update popovers, shop dialogs/buttons, onboarding
  feature tiles and settings navigation share the same warm matte materials.
- **Ajustes - Experimental (section 11)** - Rune Lab gallery with four live
  preview tiles (`settings-exp-preview-aurora|glass|metal|wow`, each with an
  Activa/Apagada status pill) plus persisted toggles "Campo aurora Rune",
  "Cristal y desenfoque", "Cristal cálido" (`settings-exp-metal-row`,
  description "Superficies mate y marca plana con luz cálida, sin reflejos
  metálicos"; lab tile "Cálido" / "Marca plana") and "Contraste editorial"
  (`settings-exp-wow-row`, description "Más profundidad y movimiento en
  auroras y acentos Rune"; tile "Wow" / "Sombra cálida"), plus reset. All four
  ship ON; each flag removes its layer at the source. Persisted keys stay
  `experimental_aurora`, `experimental_glass`, `experimental_metal`,
  `experimental_wow`.
- **Ajustes - Desarrollador (section 12)** - persisted `developer_hud` toggle
  (default OFF) mounting the compact `developer-hud` overlay (theme, mode, GPU
  renderer, active layers "Aurora · Cristal · Cálido · Contraste"; `experimental_wow`
  shows as "Contraste" in the HUD/card while its lab tile stays "Wow"/"Sombra
  cálida", measured live fps and honest dash/p95 when idle; `settings-dev-tokens`),
  version, renderer, theme/appearance, active layers, `Ritmo de cuadros` row
  `60 fps · 120 Hz · 15 Hz` ("Ambiente a 60 fps; scroll, navegación e
  interacción a la frecuencia de la pantalla (120 Hz en pantallas de 120 Hz);
  15 Hz sin foco.") and live token colour strip. The theme preview reflects the
  selected accent and only blurs its glass chip when `experimental_glass` is on.
- **Debug visual overrides** - `LUMON_DEV_SCREEN`, `LUMON_DEV_THEME`,
  `LUMON_DEV_APPEARANCE`, `LUMON_DEV_SETTINGS_SECTION`, `LUMON_DEV_AURORA`,
  `LUMON_DEV_GLASS`, `LUMON_DEV_METAL`, `LUMON_DEV_WOW`, `LUMON_DEV_HUD` and
  `LUMON_DEV_REDUCE_MOTION` in `dev_env` are debug-build-only and never read in
  release builds.
- **Depth & shapes** - soft warm-black `theme::shadow(t)` (dark alpha 0.44 /
  light 0.12) on dialogs, popovers, panels, hero, cards, swatches/preview,
  buttons and keycaps; continuous corners on dialogs, panels, cards, preview,
  swatches and controls. Rune vector work includes the theme-preview wave
  (`theme-preview-curve`), onboarding contours and landing orbital arcs
  (`landing-orbit-ring`).
- **Motion** - pointer-reactive `Live` landing parallax/warm aurora, clocked
  aurora only when not under Reduce Motion, pulsing selected live Fleet marker
  halo and unread badge, product quick-add press scale and the one-shot update
  prismatic lens (`src/transition.rs`). Landing glow loops honor Reduce Motion
  and the wordmark has no text shadow; onboarding band has no radial glow or
  conic sheen; hero aurora is still or slow drift with no conic sheen.
- **Theme and accent pickers** - all seven theme radios visible in onboarding
  (Carbón, Crema, Matcha, Terracota, Café, Cobalto, Gris; radiogroup semantics,
  descriptive taglines); in Ajustes → Preferencias the Tema and Color de acento
  controls are compact dropdown buttons (`settings-theme-dropdown`,
  `settings-accent-dropdown`) opening window-root anchored menus
  (`theme-dropdown-menu`, `accent-dropdown-menu`; seven theme options
  `theme-*`, eight accent options `accent-*` incl. `accent-gris`; default
  Terracota) with a transparent outside-click dismiss layer
  (`settings-dropdown-dismiss`). Command palette offers direct named theme,
  appearance and `Usar acento <label>` actions. Option keys
  `theme-mono|color|emerald|sunset|violet|cobalt|gray` and stable enum variants
  are unchanged; aliases `carbon`, `crema`, `matcha`, `oliva`, `terracota`,
  `cafe`, `gris`/`gray`/`neutral`/`blanco`/`negro` are accepted in
  palette/env/persistence.

### 14.2 Forbidden

- No metallic/gamer styling: no liquid-metal orbs, metal rims, holo/chrome
  lettering, plastic gloss, coloured accent glow/halo or accent shadow on
  primary buttons, cart badge, toggles, selected chips or theme swatches, no
  neon/fire/plasma/CRT/electric arcs. Keep `metal_frame`, `holo_text`,
  `plastic` as passthroughs and never compile the legacy WGSL files back into
  the product.
- No glass/blur, gradient text or gamer effects over product photos, dense
  lists, maps, text blocks or form fields; data panels and cards stay opaque
  matte. `BackdropBlur` only on modal scrims (sigma 10) and the
  theme-preview/lab glass tile while `experimental_glass` is on.
- No decorative radial/conic background outside landing, onboarding band, hero
  wash and theme preview; onboarding band has no radial glow or conic sheen;
  no map shimmer, zone ring or hero conic sheen; no contours/glints/divider/metal
  rim on the home hero; landing wordmark has no text shadow.
- No animated map sheen or fake live activity; stale GPS/offline states stay
  still. Status is never colour-only.
- No heavy drop shadows on data cards; no new framework or second Rune rev.

### 14.3 Proposed research - NOT shipped (do not implement without approval)

- Full `rune-fx` layer pipeline (fluted glass, lens distortion, fire/plasma,
  electric arcs, shockwaves, motion blur) and `rune-light` global illumination
  are not part of the current build; the shipped warm matte layer uses only the
  `aurora` `ElementShader` and built-in `BackdropBlur`/`Shadow`/vector
  primitives.
- Quality tiers (Off/Balanced/High), map water shimmer / light band and
  system-material glass panels remain proposed, not shipped.
- The update transition (`HotSwapCompositor` in `src/transition.rs`) remains
  the only custom compositor; Worker-compiled WGSL pipeline cache, transparent
  fallback, headless snapshots bypass capture, Reduce Motion instant cut.

### 14.4 Performance, frame pacing and fallback contract

- **Frame pacing:** `AMBIENT_FPS = 60.0` caps unsteered animation at 60 fps;
  `UNFOCUSED_FPS = 15.0` caps visible unfocused windows; Rune's steered pacing
  lifts the cap immediately for pointer/wheel/key/touch input and holds the
  display refresh rate while scrolling, dragging or navigating (120 Hz on
  120 Hz panels, 60 Hz on 60 Hz panels). The developer HUD shows `diagnostics::live_fps()` (drawn frames over
  a half-second window, `— fps` while idle/headless) and Ajustes → Desarrollador
  lists the active `Ritmo de cuadros` values.
- **Blur budget:** `BackdropBlur` is limited to modal scrims (sigma 10), the
  theme-preview/lab glass tile while `experimental_glass` is on, and the
  location-gate floating address box over the full map. Repeated
  cards, product hearts, badges, hero controls, titlebar buttons, search
  fields, popovers, notifications, toasts, settings cards and the HUD use
  matte/translucent fills without per-frame blur passes.
- **Shader clocks:** the `aurora` and location-gate `liquid_glass` shaders are
  active and prewarmed (`rune_fx::shader_specs()` returns 2 specs); their
  clocks attach only when animated and not under Reduce Motion. `metal_frame`,
  `holo_text` and
  `plastic` are passthroughs with no clock or shader pass; `liquid_metal` code
  and the legacy WGSL files are not compiled in. Unavailable shaders fall back
  to token fills/ink.
- Keep the aurora on the listed brand/preview/hero/onboarding/shell surfaces;
  never put it inside virtualized product grids. Loops respect Reduce Motion
  and hold at rest; experimental flags remove layers at the source; theme
  appearance changes never mask.
- Budget: 60 fps ambient cap with 120 Hz interaction pacing on 120 Hz panels;
  report any visual/perf check not run honestly. Reduced motion cuts loops/motion; never rely on animation alone.

### 14.5 Horizontal strips (reachability contract)

Category pills, business cards, offers, picks, recent/reorder strips,
storefront category chips and active-filter chips are bounded horizontal
shelves. They never depend on a hidden scrollbar or horizontal trackpad swipe:

- `ui::rail(key)` enables `scroll_x_wheel(true)`, mouse drag
  (`scroll_mouse_drag(true)`) and an `on_wheel` handler that translates
  vertical/horizontal wheel and trackpad deltas into horizontal scroll instead
  of letting the enclosing page swallow them.
- Section headers place `ui::rail_nav(rail_key, t)` (two 30 px round buttons
  `…-nav-prev` / `…-nav-next`, aria labels "Desplazar a la izquierda/derecha")
  that scroll the named viewport by ~one page (420 pt). Keyboard focus,
  focus ring and hover/press states follow shared button primitives.
- Rails keep `scroll_edge_fade(24)` so clipped content reads as scrollable, and
  `rail_item` snap alignment stays start-aligned. The behavior is covered by
  `horizontal_rails_scroll_by_wheel_drag_and_arrow_controls` (arrow, discrete
  wheel, precise trackpad translation).

## 15. Information architecture (v0.2)

LUMON's discovery surfaces are designed for hundreds of thousands of businesses
and millions of products: every section is bounded, every list has an explicit
way to grow or leave, and filtering happens on the catalog index
(`src/index.rs`) before elements are built. Visual identity follows v0.4 -
seven matte themes (Carbón default, Crema, Matcha, Terracota, Café, Cobalto, Gris) with
opaque matte surfaces, 1 px
hairlines, soft warm ambient shadows, the reduced warm aurora per
section 14, and the 4 px grid.

### Catalog feed section order (Cliente Inicio -> Catálogo)

Cliente Inicio defaults to the map home (see "Map home" in section 5); the
following sections appear in `home-scroll` when the Mapa/Catálogo toggle selects
Catálogo:

Top to bottom inside `home-scroll`:

1. Product and business search beside the location selector. The titlebar
   command palette is labelled “Comandos” to distinguish these entry points.
2. Featured hero (192 px wide, 144 px compact) with copy/photo split, reduced
   warm aurora under a veil and one primary accent action (default Terracota).
3. Up to 16 category shortcuts and “Ver todas”.
4. Bounded product grid with sort, favorites and “Ver todos”.
5. Up to 12 businesses and “Ver todos”.
6. Up to six picks. Use “Descubre productos” without history. Use “Para ti”
   only with real favorites or orders.
7. "Vuelve a pedir" when the session has placed orders, then recently viewed
   when the session has relevant data.

Rails scroll under user control. Keyboard focus, wheel scrolling and edge fades
support browsing. A section must stay bounded as the catalog grows.

### Search-mode behavior

A nonempty search replaces editorial sections with matching products, then
matching businesses when available. Clearing restores discovery. The command
palette keeps session search history. Home and Explore share the same ordered
product results and count. Relevance ranks names above category, business and
sector matches. A chosen location breaks ties by distance within each rank,
followed by catalog order. All five sort choices apply to both surfaces.

- **Home** keeps the section count and “Ver todos” together. A separate
  horizontal row shows removable category, business, price and distance
  filters, plus distance or rating when chosen as the sort. Favorites and the
  first three sort options already have controls. Filter edits restart paging.
  The product section’s “Ver todos” opens the same results. The hero's full
  catalog action removes product filters and keeps the chosen sort and layout.
- **Shortcuts** show only categories with matching products. The thumbnail
  and count reflect the selected business, price, distance and favorites.
  Changing category keeps those filters. “Ver todas” opens the category
  selector. “Ver todos” under businesses clears the local business lookup and
  focuses it. Both links expand the requested group. Opening a picker in split
  view preserves the filter column preference for a wide window.
- **Empty results** offer the actual product count available for the same
  query without filters. That action preserves the query, sort and layout.
  When the query has no catalog matches, “Limpiar búsqueda” clears just the
  text. Both actions return focus to the search field. “Limpiar todo” also
  resets the sort and filters.
- **Data reuse** follows catalog revision, query, location, filters, sort and
  changes to favorites when filtering by saved products. The business picker
  has a separate search cache. Switching profiles, signing out or clearing
  session data clears transient catalog searches and selections.
- **Pagination** in Explore and storefronts uses virtual grid rows with
  one viewport of overscan on either side and explicit “Cargar más” controls.
  Rune measures overscan in viewport multiples, independently of row height.

### Business storefront anatomy

Opened from a business card, a product card's business label or "Ver todos" on
a business; mounted inside the left panel via `State.business_view` while the
sidebar keeps its selection.

1. **Header band** — 176 px business photo with a warm-black scrim (no blur),
   overlaid with a 30 px "Volver" tonal capsule (top-left, CHEVRON_LEFT 14) and
   the business name in SECTION_TITLE (`on_accent` ink over the scrim) with
   sentence-case metadata beneath: category, rating (`5,0 (12)` or "Nuevo"),
   prep minutes and distance from the user-entered location. No second accent
   fill.
2. **Storefront controls** — search capsule `storefront-query` and a single-row
   category rail derived from this business's products, with "Todas" first
   (`storefront_category == 0`). Selected chip uses `accent_soft` + `accent_text`
   + accent hairline, not a filled accent block; the rail is one row and scrolls
   horizontally.
3. **Product grid** — the same adaptive product card as the rest of the app
   (photo-first, 2-line name clamp, real price), filtered by
   `storefront_query` (accent-folded) and `storefront_category`, sorted by
   catalog order. Counts read "N de M productos" honestly; the grid starts
   bounded and grows via a tonal "Cargar más" pill in steps of `explore_limit`.
4. **Empty state** — when search or category yields nothing: STORE 34, "Sin
   productos aquí", one sentence, and "Limpiar filtros" resetting both fields.

The storefront scrolls in its own `storefront-scroll` container with the 16 px
edge fade and 32 px bottom padding. "Volver" clears `business_view` and restores
the previous home/Explore state; switching sidebar sections or profile clears
it too. Storefronts exist only for Cliente — Negocio and Courier admin never
mount them.

### Explore filter column

Keep the heading, result count, catalog search and filter toggle above the
scrolling body. Align search with the results at 680 px of content width and
above. Below that, place search and the toggle on a second line. At less than
548 px of content width, default to results. Opening the filters temporarily
uses the whole body and “Ver resultados” returns to the catalog. Toggling
this view leaves the wide window's filter preference intact.

- **Filters** use 236 px beside the results, 12 px padding and a 14 px radius.
  Favorites and five independent disclosures cover categories, businesses,
  price, distance and sorting. Skip a sector heading that only repeats the
  category beneath it. Category counts in Explore apply the query, business,
  price, distance and favorites together before selecting a category. Keep
  business search local to its picker. Show all matching businesses in one
  virtual list, nearest first if a location is set. Down from the field
  focuses the first match. Arrow keys, Home and End move focus through the
  list. Enter applies the option. Clearing this field preserves the chosen
  business and the product search.
- **Controls** show short price and distance ranges with full Spanish labels
  and tooltips. Choose under ₡2.000, ₡2.000–₡5.000 inclusive or over ₡5.000,
  and up to 1 or 3 km. Offer location setup when distances are unavailable.
  Sort by relevance, increasing or decreasing price, distance or rating.
- **Selection feedback** on Home and Explore uses a neutral border on hover
  and the panel fill on press. Replacement fills avoid stacking translucent
  overlays over the label background. Keep contrast at or above 4.5:1.
- **Active filters** combine with the query. Changing them resets pagination
  and scrolls results to the top. Search alone keeps the grid in place while
  typing. With additional filters, show removable chips and keep the reset
  action outside the chip scroller. Empty results carry their own reset.
- **Layouts** use the same virtual grid, stable product keys and a 12 px gap.
  Default to the shared 212×238 photo card (`PRODUCT_CARD_W`/`PRODUCT_CARD_H`)
  with favorite and quick actions. The optional compact layout uses 300×92
  minimum rows with a 64 px
  thumbnail, name, merchant, price and options. Switching layout keeps the
  filters and loaded page. The preference resets at profile boundaries.
- **Counts** show total matches in the header. When more results are available,
  show loaded versus matching products beside “Cargar más”. A page adds up to
  24 products.

### Visual hierarchy rules (v0.2)

- **Fewer capsules.** At most one tonal metadata pill and one semantic/active
  pill per row or card; metadata that is not state ("25 min", "1,2 km",
  "15 productos", business name, category) is plain sentence-case caption text,
  never wrapped in a pill. Remove decorative chips before adding a new one.
- **Sentence-case metadata.** Card metadata, storefront metadata, filter group
  labels and counts use sentence case. Uppercase stays limited to the existing
  EYEBROW overlines; no new uppercase labels are introduced.
- **Photography prominence.** Photos are the largest element of every
  product/business card and the storefront banner, inset 6 px with 10 px radius
  on opaque panel cards. Overlays are limited to the interaction controls
  (heart top-right, quick-add/options bottom-right) and distance/availability
  on business photos; everything else sits below the photo on the card surface.
  Warm scrims stay subtle and never cover the subject.
- **Adaptive grids.** Product grids compute their column count from available
  panel width with the shared 212 px card width and a 10 px gap (12 px in
  storefronts), so rows fill the width, never orphan a lone card, and reflow
  cleanly when the chat panel or filter column opens or collapses. Fixed-width
  horizontal rails (categories, businesses, picks) remain single-row.
- **One accent action per region.** Primary accent fill is reserved for the
  single main action in a region; category/sort/favorite quick chips use
  `marketplace_ui::chip_row` solid cream/charcoal selection with canvas ink,
  while selected filters, choice pills and other rows use `accent_soft` +
  `accent_text` + hairline, and count/sort controls stay tonal. Every surface
  keeps matte opaque elevation, 1 px hairlines and the 4 px grid; soft
  warm-black shadows follow section 14.
- **Bounded first paint.** Home, search mode, storefront, Explore and every
  future section render a capped slice immediately, show the true total in the
  header, and expose "Ver todos" / "Cargar más" rather than growing the first
  paint with the catalog.
