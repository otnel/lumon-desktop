# LUMON Desktop — Design Direction (v0.2)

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

> **Canonical precedence (Quiet Interface):** §1.1 and the v0.2 hierarchy rules
> (§15) are the source of truth and override older component anatomy below
> whenever they conflict. Selected controls use `accent_soft` + `accent_text` +
> 1 px hairline — never a filled accent block or accent-only border. Accent fill
> is reserved for the primary CTA and active progress. Geometry: cards 14,
> dialogs 20, controls 10; buttons 44 / 40 / 32; inputs 40. Text on accent fills
> uses opaque `on_accent` at full opacity; hierarchy comes from size and weight,
> not alpha. Map markers are a documented colour exception driven by a shared
> marker descriptor and legend (§5, “Map surfaces”).

## 1. Brand position

LUMON is a contemporary neighborhood marketplace rooted in Limón, Costa Rica,
built for Limón and beyond, connecting customers, local businesses and delivery
partners. The desktop app must beat delivery apps on clarity and speed:
**commercial + operational** at once — warm enough to shop, dense enough to run
a business, calm enough to live in all day.

- Brand mark: **B3 Beacon** — two symmetric solid panels, canonical geometry
  rotated 180° about (256, 256), drawn in `t.brand` (white on near-black
  `#0A0A0B`; black on white). No text inside the mark, no gradients, no
  outlines, no rotation. `src/view.rs` uses the pre-rotated paths; do not drop
  the rotation. **Asset note:** the B3 Beacon, app icons, catalog photos,
  `assets/photos/landing-hero.webp` and `assets/media/*` are project assets whose
  provenance/trademark is not confirmed; they are excluded from public credits
  and not redistributed until confirmed (see `AGENTS.md`, “Docs, credits and
  asset exclusion”).
- Position: a native Rust + Rune window with no webview and no JavaScript; the
  UI must read as purpose-built software, never as a web template in a frame.
- Current version is **0.2.2**. Version copy is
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
- **Accent:** accent fill only for the primary CTA/active indicator; selected
  pills/rows use `accent_soft` + `accent_text` + hairline; hover is colour-only
  and never an accent border.
- **Geometry:** panels 18, dialogs 20, popovers 16, cards 14, controls 10,
  chips pill; primary buttons 44, inputs/secondary 40, compact controls 32,
  titlebar controls 32 (titlebar height 40). Page gap 24, card pad 16,
  heading→content 10, grid gap 12. Outer borders use `panel_border`; internal
  separators use `divider`.
- **Surfaces:** panel → card/row, no nested cards outside modals.
- **Motion:** keep SNAPPY press feedback and existing reduced-motion cuts; no
  new decorative loops, shadows or layout springs.
- **Shared primitives:** `src/ui.rs` (section header, focus helpers, count,
  quiet action, empty block, buttons, choice groups, disclosure),
  `src/marketplace_ui.rs` (product/business cards), `src/merchant_ui.rs` (ops
  headers, metric grid, badges, buttons, fields, modal shell, admin
  `toggle_switch`/`toggle_row`). Existing element keys, roles, labels and
  actions stay stable.

### Interaction and feedback

- Shared action buttons use 10 px corners, including merchant and Fleet forms.
  Keep 4.5:1 label contrast for resting, hovered and pressed primary actions.
- Use one product name per card. Suppress a category that repeats it. Keep
  prices aligned and give favorite and quick-add controls 32 px targets.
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

### Landing cover (launch / signed out)

`src/landing.rs` is the full-window branded cover shown on launch and after
sign-out, not an operational workspace. It keeps the centered composition and
copy ("Tu barrio es un mundo."), and is the **sole surface** allowed the
following effects:

- The Ultramar field may use layered ambient radial glows with slow breathing,
  and the bundled coconut-world artwork is split into three internal parallax
  layers: town/palms (`coconut-town.webp`, back), coconut body and road
  (`coconut-base.webp`, mid) and the delivery scooter (`coconut-scooter.webp`,
  front). `coconut.webp` remains the source artwork.
- Pointer-reactive depth uses `Live` bindings (`on_pointer_move_local` +
  `tx.live_only()`): far/mid fields, glow, world offset/tilt and the internal
  art layers respond to the pointer without view rebuilds or layout. Leaving
  the window resets them.
- The two action pills may use subtle backdrop-blur glass
  (`BackdropBlur::new(18.0)` + translucent tint, hairline and top highlight)
  only when `cx.blur_allowed()`; otherwise they fall back to a higher-alpha
  opaque treatment. Hover/press uses a short scale spring (1.018 / 0.974) and
  120-180 ms curves.
- Entrance choreography is one-shot (wordmark, tagline, actions, world, field;
  under ~1.2 s). Loops are limited to slow breathing, beacons/citrus rotation
  and a tiny scooter idle bob. Reduce Motion disables pointer parallax, holds
  loops at their calm pose and snaps the entrance to its final pose; controls
  remain usable immediately.
- Keep stable keys: `landing`, `landing-wordmark`, `landing-tagline`,
  `landing-coconut`, `landing-version`, `landing-primary`,
  `landing-secondary`, `landing-drag`, plus
  `landing-coconut-{town,base,scooter}`.

No glass, blur, glow or parallax layer is allowed over operational data,
panels, dialogs or forms; this exception ends at the landing cover.

## 2. Themes

Five theme styles in Ajustes (`src/settings.rs`), onboarding and the command
palette cycle:

| Style | Role |
|---|---|
| Monocromo (default, `Mono`) | Main theme. Black, white and grey only — dark and white. |
| Ultramar (`Color`) | Additional chromatic theme. Electric Ultramarine `#4166F5` accent on ink navy / cool neutral. |
| Esmeralda (`Emerald`) | Additional chromatic theme. Mint/emerald accent on forest / cool green-neutral. |
| Atardecer (`Sunset`) | Additional chromatic theme. Coral/terracotta accent on warm ink / warm neutral. |
| Violeta (`Violet`) | Additional chromatic theme. Violet accent on deep violet ink / cool lavender neutral. |

Appearance is a separate axis: `Sistema` (follow OS via `cx.system_dark()`),
`Claro`, `Oscuro`. `State` holds `theme_style: ThemeStyle` and
`appearance: Appearance`; `view.rs` resolves `dark` and calls
`theme::tokens(dark, style)`. Never mix dark chrome with light panels.

### 2.1 Monochrome — dark (primary) and white

| Token | Dark | White |
|---|---|---|
| canvas / panel | `#0A0A0B` / `#141415` | `#EFEFEF` / `#FFFFFF` |
| panel_border / control / control_strong | `#242427` / `#1C1C1E` / `#27272A` | `#E2E2E2` / `#F4F4F4` / `#E8E8E8` |
| text / text_secondary | `#F5F5F5` / `#A1A1A6` | `#0A0A0B` / `#616161` |
| brand / hover / press | `#FFFFFF` / white 5% / white 9% | `#0A0A0B` / black 4% / black 8% |
| accent / accent_hover / accent_press | `#F5F5F5` / `#FFFFFF` / `#D4D4D8` | `#0A0A0B` / `#27272A` / `#000000` |
| accent_text / accent_soft / on_accent | `#F5F5F5` / white 8% / `#0A0A0B` | `#0A0A0B` / black 6% / `#FFFFFF` |
| success / success_soft | `#F5F5F5` / white 10% | `#0A0A0B` / black 6% |
| warning / warning_soft | `#D4D4D8` / white 8% | `#52525B` / black 5% |
| danger / danger_soft | `#E5E5E5` / white 10% | `#52525B` / black 7% |
| info / info_soft | `#D4D4D8` / white 8% | `#52525B` / black 5% |
| scrim | `#000000` 65% | `#0A0A0B` 50% |

Monochrome carries **no hue**: semantic tokens collapse to text/neutral tones;
status is conveyed by icon, dot, label and border, never colour alone.

### 2.2 Ultramar (`Color`) — dark and light

| Token | Dark | Light |
|---|---|---|
| canvas / panel | `#070B16` / `#10172A` | `#EEF2FA` / `#FFFFFF` |
| panel_border / control / control_strong | `#273355` / `#18223A` / `#243457` | `#D3DBEC` / `#E8EDF8` / `#DAE3F7` |
| text / text_secondary | `#F6F8FF` / `#A7B4D4` | `#0C1222` / `#54607B` |
| brand / hover / press | `#FFFFFF` / white 6% / white 10% | `#0C1222` / ink 4% / ink 8% |
| accent / accent_hover / accent_press | `#4166F5` / `#6A87FF` / `#3554D9` | `#4166F5` / `#3257EA` / `#2747C7` |
| accent_text / accent_soft / on_accent | `#C2CEFF` / blue 22% / `#FFFFFF` | `#2F53DD` / `#E1E9FF` / `#FFFFFF` |
| success / success_soft | `#45D6A0` / 16% | `#0A7D63` / `#E2F5F0` |
| warning / warning_soft | `#F7B955` / 16% | `#B45A00` / `#FFF0DC` |
| danger / danger_soft | `#FF7D8A` / 16% | `#C92A3D` / `#FDE8EB` |
| info / info_soft | `#6BB6FF` / 16% | `#1F63CC` / `#E4EEFF` |
| scrim | `#030611` 72% | `#070B16` 55% |

Additional chromatic themes share the same token ladder with their own accent
and tonal family: **Esmeralda** (`#34D399` dark mint accent on forest `#06120F`;
`#0B8A63` light emerald on `#EEF6F2`), **Atardecer** (`#FF7A59` coral with ink
`on_accent` on warm `#140C0B`; `#C2410C` light terracotta on `#FBF2EE`) and
**Violeta** (`#7C3AED` on `#0C0716`; `#7C3AED` light on `#F5F2FB`). Monochrome
stays the default; all five styles are selectable in Ajustes, onboarding
(`Mono` / `Ultramar`, with “Más temas” revealing Esmeralda, Atardecer and
Violeta, and auto-expanding when one of those is active) and the command
palette cycle.

**Token rules:** use only the `Tokens` fields listed here. Accent is reserved
for the primary CTA, selected nav/category/tab/option, active step, focus,
action badges, interactive highlights and the documented map-marker exception —
never decoration. Semantic colours only for real status (toast, order status,
destructive row, favorite heart, rating star). Depth is tonal; **zero drop
shadows** everywhere.

## 3. Typography (OpenMono via Rune; selectable in Ajustes)

| Style | Size / weight / line | Use |
|---|---|---|
| DISPLAY | 34 / 700 / 37, tracking -0.8 | hero headline only |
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
“CONTROL DE AGENCIA”); sentence-case metadata stays sentence case.

## 4. Layout architecture

- **Titlebar**: 40 px, borderless, no divider, whole bar `window_drag()`. Left:
  sidebar toggle 30×30 (radius 10). Collapsed sidebar shows Beacon 15 + "LUMON"
  (CHIP_TITLE) in the freed slot. Cliente right: command capsule (“Comandos”),
  notifications bell capsule, cart capsule, over the native window-control
  inset; every button calls `no_window_drag()`. A “Mostrar chat” capsule appears
  while an active order's chat is collapsed.
- **Sidebar**: ~20% of window width (clamp 220–320), directly on canvas with no
  card or border. Nav pills 36 px, radius 10, icon 17 + NAV_LABEL; the active
  nav pill uses `control_strong` fill, an accent-tinted hairline, `accent_text`
  and a 2×14 px accent indicator at the left edge (content selection pills
  follow §1.1's `accent_soft` + `accent_text` + hairline rule). Cliente badges:
  Pedidos = order count, Favoritos = favorites count (h 18, min-w 18, radius 9;
  accent fill when active). Bottom: profile chip (48 px capsule, radius 24;
  32 px avatar disc + 9 px accent status dot, role label, account email when
  signed in, chevron) and the dynamic version line
  `v{version} Hecho para Limón y el mundo` (from `updater::current_version()`;
  currently `0.2.2`). Signed-in accounts open an account popover with "Cerrar
  sesión"; pre-auth/headless scenes keep the profile cycle. Collapsing hides it
  instantly; panels expand.
- **Panels**: radius 18, 1 px hairline, padding 18, gap 12; panels row gap 10,
  outer padding 12. With an active order + Cliente, the temporary
  customer↔courier chat mounts as `panel-right` (40/40 split) and disappears
  when the order is gone.
- **Dialogs**: centered on `t.scrim`, radius 20, hairline border,
  `clip_rounded`. Sizes: product 780×540, checkout 640×560, location 660×≤680,
  tracking 640×600, onboarding 660×520, command palette 640×520. Dismiss only
  on outside click, X button or Escape (`.modal_tx(true, …)`); clicking inside
  never closes.
- **Popovers**: notifications pinned top 46 / right 14, 340 wide, max-h 420,
  radius 16. Toasts pinned bottom 16 / right 24, gap 8.
- **Scroll**: main panels scroll inside `panel_shell` with `scroll_edge_fade(16.0)`;
  dialog bodies scroll in their own column.
- **Windows-first**: the supported build/update path is Windows x64; document
  other targets as best-effort.

## 5. Components

### Hero (Cliente home)
The 144 px banner has an 18 px radius, a single inert tonal wash and a hairline.
The three slides feature a product, the largest category and a business ranked
by distance when a location is available. Without named categories, the second
slide links to the full catalog. The 38% photo pane uses catalog media.
A 172 px card extends 64 px across the seam. It separates name, price or rating
and metadata. Reserve 80 px on the right of the copy column to clear the card.

Use a short DISPLAY heading, a single line of catalog information, a 40 px
primary button with 10 px corners and a quiet “Explorar” action. The primary
button reads “Ver producto”, “Ver categoría” or “Ver negocio”. Its accessible
name identifies the item. The card and button open the same destination.
Place 32 px previous/next controls at the top right and a tonal track at the
bottom right. Indicators change width from 7 to 18 px within fixed 28×28
targets so the next slide never shifts the hit areas.

With chat open, omit the photo, card, caption and secondary action. The actual
item name becomes the 22 px title (two lines). Reserve 104 px on the right for
the controls at the 960 px minimum window width.

### Top row
Search capsule 40 px radius 10 (`SEARCH` 17, input, X clear 32 px when
non-empty) + location pill 40 px radius 10 (30 px accent_soft MAP_PIN tile,
"Ubicación" + current user location or "Elegir ubicación", CHEVRON_DOWN 14).
Home and Explore share the search field behavior. Editing the query resets
the loaded page. Clearing returns focus to the input. Home shows results for
non-blank queries and shortens the placeholder while chat is open.

### Categories
Section heading = EYEBROW "EXPLORA" + SECTION_TITLE "Categorías"; trailing count
("N categorías") + tonal "Ver todas". Rail is a single horizontal row derived
from the catalog. Keep categories with at least one matching product in
catalog popularity order, capped at 16. Pill tiles h 40, radius 20, 30 px
product-photo thumb (radius 15), name TAB_LABEL, real count CHIP_SUB; "Todas"
first. **Selected uses `accent_soft` fill + `accent_text` + hairline**, never a
filled accent block.

### Product card
212×228, radius 14, `control` fill, hairline. Photo 124 px with subtle bottom
scrim (`panel` 55% → 0%). Overlays: favorite heart 32 px top-right (`panel` +
hairline; CHECK when saved / HEART otherwise), quick-add 32 px bottom-right
(accent fill, 15 px PLUS for a direct add or SLIDERS for the options picker
in `on_accent` — the only accent overlay on a photo). No
promo badge, no price on the photo. Body pads 10, gap 2: name CARD_TITLE clamp 2,
sentence-case business caption (omit an empty category or one that repeats
the item or business name), spacer, **price** PRICE bottom-left and an options-count CAPTION
bottom-right when the product has options. Click opens the product window;
quick-add adds directly when there are no options (toast) or opens the window
when options exist. Sort pills, a `Favoritos` heart toggle and the active "Solo
{negocio}" chip sit in the section header; clearing filters resets the favorites
toggle too.

### Business card
252 wide, radius 14, sorted by real haversine distance from the user-entered
location. Photo 110 + 52→58 px scrim with distance pill top-left ("1,2 km",
CAPTION, `panel` + hairline). Body pads 12, gap 5: name CARD_TITLE + STAR 11
(`warning`) rating "5,0 (12)" or "Nuevo"; category · prep minutes
CAPTION; address + ARROW_RIGHT 14. Click opens the business storefront
(`State::business_view`); it is not a filter toggle.

### Picks — "Para ti"
Horizontal strip (`scroll_x`) of at most 6 picks; 250×92 cards, radius 14, 56 px
thumb radius 10; category eyebrow, name clamp 2, price + business. Scoring uses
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
limpiado"); horizontal `scroll_x` row of 226×80 cards (radius 14, 56 px thumb
radius 10, category eyebrow, 1-line name, `price · business`). Tapping a card
reopens the product window and moves it to the front. "Vuelve a pedir"
(`reorder_section`) reuses placed orders when available.

### Explore browser
See §15 “Explore filter column” for the fixed toolbar, split view, filter
groups, photo grid, compact list and pagination. One empty block offers a
recovery based on the query and the active filters, as described in §15.

### Product window
780×540, radius 20; photo 42% / info 58%. Header 56 px: uppercase category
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
640×560, radius 20. Header ~64 px: step caption "Paso n de 4" (hidden on Done) +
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

**Layers** (`src/map_tiles.rs`): four raster basemaps, labeled in Ajustes —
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
wheel / +/− zoom, click pick); static Cliente/Courier admin preview panels
outside the modal stay read-only. The Fleet map auto-fits around fresh fixes +
selected trail (or
honest fallbacks), or uses manual center/zoom clamped 9..layer max (manual max
17) when the admin pans/zooms.

**Pin marker exception**: map markers are the only accent-filled non-CTA
elements. The shared location pin is 22 px `panel` with a 2 px accent border and
an 8 px accent core (`zone-pin`). Fleet markers use one shared descriptor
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
Titlebar capsule (h 32, radius 10, `control`, hairline, COMMAND 14, "Comandos",
"Ctrl K" keycap). Dialog 640×520, radius 20: search row 60 px; scrollable groups
in fixed order Búsquedas recientes → Acciones → Categorías → Negocios → Productos,
each only when non-empty. Row 44 px, radius 10, icon 15 accent_text, CARD_TITLE
label, CAPTION hint. Actions: Ir a Inicio, Ir a Explorar, Ir a Pedidos, Ir a
Favoritos, Ir a Ajustes, Abrir carrito, Cambiar ubicación, Ver introducción,
Cambiar perfil. Max 12 rows; empty "Sin resultados"; activating a row runs its
action, closes and clears the query.

### Toasts
Bottom-right stack, max 4, 2.8 s auto-dismiss via `wake_after`. Pill 44 px,
radius 22, `panel` fill, 1 px border in the semantic colour (`success` / `info`
/ `danger`), 22 px soft status circle with 12 px icon, NAV_LABEL text, X 12.
`role("status")`; click dismisses. Copy: "Agregado al carrito", "Guardado en
favoritos", "Pedido agregado al carrito", "Filtros restablecidos", "Historial
limpiado", "CSV copiado al portapapeles".

### Onboarding
First-run dialog 660×520, radius 20. 120 px header band: accent wash, radial
glow and conic sheen (14 s rotation) behind the Beacon 30 + "LUMON" eyebrow,
PRODUCT_TITLE "Bienvenido a Lumon Desktop", body copy; all ambient layers are
inert and clipped to the band. Three feature rows (`control`, 34 px accent_soft
icon tile, icon 18): "Cerca de ti" (live catalog counts), "Pedidos de esta
sesión" (cart, delivery, payment, tracking) and "Hecho para teclado" (Ctrl K
keycaps). Preference pills mirror Ajustes and apply immediately: **Tema**
(Mono / Ultramar, plus "Más temas" revealing Esmeralda / Atardecer / Violeta;
auto-expanded when an extra theme is active) and **Apariencia** (Sistema / Claro
/ Oscuro). Footer "Ahora no" (closes on Inicio) + primary "Explorar el catálogo"
(closes and selects Explorar). Dismisses on outside click, Escape or either
button. Reopen from Ajustes → Introducción or palette "Ver introducción".

### Settings — Ajustes
Full-page preferences layout replacing the workspace/sidebar while open:
two columns on the page canvas (`settings-page`, px 28, pt/pb 18, gap 28).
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
"Monocromo · Sistema" caption right) above a per-page scroll
(`settings-scroll`) containing the section's group title
(`settings-group-title`, e.g. "General") and one full-width rounded group card
(`panel` fill, 12 px radius, `panel_border` hairline, px 16/py 4, gap 0).
Each setting is a `setting_row` (title 14/600 + muted 12/500 description left,
control right-aligned, py 12) separated by visible `panel_border` hairlines;
wide controls use `setting_block` (label/description above the full-width
control, e.g. theme swatches). One section card is mounted at a time, keyed
`settings-{theme,map,renderer,update,security,profile,session,shortcuts,data}-card`.

1. **Preferencias** (`settings_section = 0`, default; group "General",
   `settings-theme-card`): Apariencia 3-way track (Sistema/Claro/Oscuro, 300 px);
   Movimiento 2-way track (Sistema/Reducido, 220 px, persists
   `motion=reduced`); Fuente row (dropdown-style `settings-font-open` showing
   the current family; description lists its available variants; opens the
   font picker below); Estilo block with five equal-width swatch cards
   (`theme-mono`, `theme-color`, `theme-emerald`, `theme-sunset`,
   `theme-violet`, min 112 px) in one wrapping row with real-token dark/light
   mini panels and a check mark. When non-default, a trailing "Restablecer tema"
   row (`settings-reset-theme` pill) resets Monocromo/Sistema/motion with the
   info toast "Tema restablecido".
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
   info toast. Reset preferencias restores OpenMono immediately.
8. **Atajos** (`settings-shortcuts-card`): rows Buscar y comandos (Ctrl K),
   Cerrar ventanas (Esc), Navegar (Tab), Activar (Enter), each with one-line
   description and keycaps.
9. **Datos** (`settings-data-card`): rows Catálogo (Cliente only, counts), Mapa
   (layer attribution), Versión (`v{version} · Rune`), Licencia
   ("MIT + NOTICE · código disponible"), then the credits line pointing to
   `ACKNOWLEDGEMENTS.md` / `THIRD_PARTY_NOTICES.md`.

#### Font picker modal
`settings-font-open` opens `settings-font-scrim` / `settings-font-dialog`
(560 px wide, height `clamp(window_h - 40, 360, 620)`): title "Fuente de la
interfaz" + "Actual: {family}" + Cerrar (`settings-font-close`), autofocused
search input `settings-font-search`, a current-font **variants strip**
(`settings-font-variants`: one chip per weight rendered at that weight, e.g.
OpenMono `Regular · Medium · SemiBold · Bold · ExtraBold`; caption notes the
weights are chosen automatically by each text style), scrollable list
`settings-font-list`, and footer with match count + `settings-font-default`
("Usar OpenMono", disabled at default). Each row `settings-font-option-N` is a
radio row showing the family name, right-side metadata ("Incluida · N
variantes" for bundled OpenMono / Inter / Space Grotesk, or "Sistema · N
variantes" / "Sistema · Mono · N variantes" for installed system families from
`rune::text::installed_families()`), and a check on the active family. Rows are
deduplicated case-insensitively, bundled families first, then installed fonts
sorted. Choosing a row calls
`Tx::set_font_families(css_family(name), css_family(name))`, closes the modal,
and persists `font_family=<hex>` in prefs; startup reads it before building
Rune and passes the CSS-quoted family to both `AppSpec::families` slots so the
first frame already uses it. Default is OpenMono (`DEFAULT_FONT_FAMILY`).
"Restablecer preferencias" and the modal's default button restore
OpenMono and apply it immediately; all available family weights are used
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
  Panel: page header, 176 px hero banner (cover photo, scrim, status and Ver
  pedidos / Editar negocio), 4+3 shortcut deck (`negocio-shortcut-*`), 4 KPI
  tiles and responsive catalog/orders workspace split. Pedidos: stage tabs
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
  abiertos), a courier picker, then a **side-by-side map/detail layout**: map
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
    16 tonal cards, hairline borders, zero shadows, `toggle_switch`/`toggle_row`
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

- **Tonal ladder only**: canvas → panel (+1) → control (+2) → control_strong
  (+3) → accent. Cards, chips, inputs and row tiles sit on `control`; hover/
  selected use `hover`/`press` overlays or step to `control_strong`; photo
  overlays and popovers use `panel` + `panel_border`. Never use shadows, blur,
  glass or a second surface tone inside a panel.
- **Photo layers (bottom → top)**: image/skeleton → bottom scrim (`panel` 55% →
  22% → 0%) → non-interactive caption/pills → interactive overlays (heart,
  quick-add). Quick-add is the only accent-filled element on a photo. Decorative
  scrims, washes and ambient bands are `.inert()` so they never steal pointer
  events.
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

- **Two axes, immediate effect**: `ThemeStyle` (Monocromo default, Ultramar,
  Esmeralda, Atardecer, Violeta) × `Appearance` (Sistema / Claro / Oscuro).
  Changeable from Ajustes → Tema, the onboarding sheet, the command palette
  cycle and persisted locally (`persistence.rs` stores theme, appearance,
  motion, map layer/detail/auto-fit/sync, user-entered location, sort,
  favorites, `onboarding_seen`, local merchant products, agency name, local
  Fleet console records and `auto_update`). Legacy manual courier and sample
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
  840 px, radius 20, panel + hairline, no outside dismiss) with Inicia sesión /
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
  30 for the onboarding beacon. Default stroke 1.75; never above 20 in normal UI.
- **Colour**: inherited from tokens — `text_secondary` neutral, `accent_text`
  active/leading, `on_accent` on accent fills, `danger` for a saved heart,
  `warning` for the rating star, semantic colour inside status circles. Map
  markers use the §5 descriptor exception.
- Icon-only buttons (heart, quick-add, clear, close, bell, toggle, stepper, map
  pins) always carry `.label()` and `.help()`; every other icon pairs with text.
  No coloured icon bubbles except semantic status circles (toast 22, notification
  26, KPI 26, feature/settings tiles 34–40).

## 9. Motion (60 Hz)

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
- Loops: photo skeleton = 100 px shimmer sweep (`LoopSpec::slide(1.6, …)`);
  onboarding header band sheen = 14 s rotation + static radial glow. The hero has
  **no** glow or sheen. There is no map shimmer and no zone ring.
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
  map settings segmented tracks, Fleet incident filters, severity/category/
  courier pickers, role preview pills and retention/theme pills; `.role("group")`
  + label on live maps. `.checked()` reflects selection on every
  pill/tile/option/toggle (categories, sort, business filter, favorites, theme,
  appearance, map layer/detail/follow/sync, location, options, password reveal,
  Fleet role/filter/severity/category/preset pills). Fleet permission denials are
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
- **Focus and inertness**: focus ring `t.accent`; input capsules use
  `focus_within_ring(1.5, 0.0, t.accent)`; visible in all theme × appearance
  combinations. Decorative layers are `.inert()`; the titlebar drag region never
  blocks buttons (`no_window_drag()`); tooltips use `.help()` and
  `.help_keys(["Ctrl", "K"])`.
- **Contrast**: body/caption text ≥ 4.5:1 on canvas, panel and control (Mono dark
  `#F5F5F5` / `#A1A1A6` on `#141415`; Mono white `#0A0A0B` / `#616161` on
  `#FFFFFF`); on-accent text uses opaque `on_accent` (Monochrome dark
  `#0A0A0B` on `#F5F5F5`; Ultramar `#FFFFFF` on `#4166F5`); never place
  `text_secondary` on `control_strong`; disabled text stays legible
  (`text_secondary` on `control`). Status is never encoded by colour alone —
  pair with icon, dot, label or border. Keep stable element keys; tests and
  automation depend on them.

## 12. Anti-generic checklist — what we never ship

- **Generic stock cards**: placeholder images, lorem copy, invented product
  names, or cards that ignore their job. Every card has the specified anatomy
  and real catalog/State data.
- **Pill spam**: more than one tonal metadata pill plus one semantic pill per
  row; wrapping every word in a capsule; decorative chips with no data.
- **Gradient text or gradient buttons; glow shadows; glass blur; neon or purple
  ambience**; decorative radial backgrounds outside the onboarding band (the
  hero uses only its wash).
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
  mascots, drop shadows, whole-row `press_scale`, delayed hover tweens, layout
  springs on large grids.
- **Fake personalization**: "Para ti" claims without history.
- **Unlabelled icon buttons; click-inside dismiss bugs; missing Escape.**
- **Hype or English copy**; prices without `₡` or dot thousands; stale
  zero-fee/zone-ring/Limón-only-map/hero-glow copy; missing map attribution;
  missing disabled/empty/loading/error states; hardcoded colours or new
  tokens/text styles/icons outside the lists above; calling the project
  "open source".

## 13. Verification

- Before claiming UI work done: `cargo test` (Rune `Runtime` tests with
  `#[cfg(test)]` scenes/fixtures across Mono dark/light, Ultramar, Esmeralda,
  Atardecer and Violeta; product, cart, payment, location, palette, chat,
  courier, merchant, favorites, settings, onboarding, storefront, explore,
  signin, and Fleet scenes). Production/dev binaries have no built-in scenes or
  demo catalog; the legacy perf script needs a catalog fixture or live cached
  catalog. Report any visual/perf check not run honestly.
- Manual checks: Ctrl/Cmd+K opens and filters; Esc closes each dialog; outside
  click closes and inside click does not; theme and appearance switch live in
  all five styles; favorites persist in-session and badge; onboarding reopens
  from Ajustes; settings reset confirmations cancel safely and confirm
  destructively; password reveal toggles; map layer changes update tiles and
  attribution; every map shows its required attribution; Fleet Panel shows the
  map/detail side-by-side layout; Administration disclosures expand/collapse and
  audit virtualizes; version text comes from the crate version.
- Report any check you could not run. If code and this document disagree, fix one
  of them in the same change.

## 14. Shaders, light and materials (effects direction)

Effects serve hierarchy and feedback, never decoration noise. Every effect
declares a purpose, a duration, a reduced-motion end state and an
`El::effect_fallback` — if it cannot name all four, it does not ship. Monochrome
themes (main) use luminance only: white-alpha washes and light on dark,
black-alpha washes on light, no hue. Ultramar uses Electric Ultramarine
`#4166F5` as restrained light only — low alpha, never a saturated fill, glow or
neon.

### 14.1 Shipped effects

| Surface | Effect | Purpose | Duration | Reduce Motion | `effect_fallback` |
|---|---|---|---|---|---|
| Hero (Cliente home) | Accent wash + hairline only (`hero-wash`); **no glow, no conic sheen** | Ground the compact editorial banner | Static | Static | `t.panel` + accent wash |
| Onboarding band | Radial glow + conic sheen inside the 120 px band, behind the Beacon | First-run focus | 14 s rotation, loop | Static rest pose | `t.accent_soft` wash |
| Photo skeleton | 100 px shimmer sweep | Loading feedback on real photos | 1.6 s slide, loop | Flat `t.control` block | `t.control` fill |
| Dialogs + palette | Opacity mount transition (`Transition::opacity`) | Layer hierarchy | 0.12–0.18 s ease-out | Instant end state | Opaque `t.scrim` + `t.panel` |
| Toast | 1 px semantic edge highlight | Status confirmation | 0.16 s in, 2.8 s life | Static solid edge | 1 px semantic border |
| Order confirmation | One-shot pop + expanding ring behind the 56–64 px check circle | Reward the committed order | 0.34 s / 0.9 s one-shot | Snap to end pose | Static `t.text` circle + check |
| Update accepted (`Reiniciar`) | Full-window WGSL prismatic refraction wave: irregular lens field, front/body/wake regions, localized chromatic aberration, soft bloom, perimeter leaks and tiny origin particles over the newly composed frame | Celebrate the update hand-off | 1.7 s one-shot | Instant cut + notice | Transparent `effect_fallback`; CPU/no-GPU path shows destination immediately; post-update notice persists briefly |

The update effect runs **only** when the user accepts the bottom-left update
prompt; profile switches, section navigation, storefront open/back, theme and
appearance changes apply immediately with no mask. The prompt reads
“Actualización lista · vX.Y.Z” / “LUMON vX.Y.Z está lista. Tus sesiones siguen
activas mientras se reinicia.” (or the unversioned copy for the dev `--scene
update` fixture) with **Reiniciar** and **Después**; during the first moments the
primary button shows “Reiniciando…”. Accepting a verified prepared update commits
the new version after the sequence and relaunches through the helper; the dev
prompt without a staged update keeps the post-update notice behavior. The
sequence hides the old frame at blackout and transforms only the new frame
through the lens, so there is no crossfade ghosting and no duplication in
checkout or tracking. After settle, a bottom-left card shows “Interfaz
actualizada / Tu sesión sigue activa.” for a few seconds when no binary handoff
is pending.

### 14.2 Forbidden effects

- Product photos, dense lists, tables, text blocks and form fields never receive
  an effect slot; the photo skeleton is the only shader a photo may have.
- No glassmorphism over data (product, cart, order, KPI, timeline or settings
  rows); no glow shadows, no neon, no gradient text. The landing cover's subtle
  glass pills and ambient glow are the documented exception.
- No radial/conic background outside the onboarding band and landing cover; the
  hero uses only its wash. Decorative layers are `.inert()` and clipped to their
  surface.
- No animated map sheen, no selected-zone pulse ring.

### 14.3 Proposed research — NOT shipped (do not implement without approval)

The following were explored in earlier design notes (archived under
`docs/archive/EFFECTS.md`) and are **not** in the product. They must not be
described as shipped or implemented casually:

- **Glass materials** (`El::system_material`, `El::backdrop_blur`,
  `App::window_backdrop`): proposed for floating chrome only; would require a
  fallback ladder to solid `t.panel`, neutral (no hue) tint, ≥4.5:1 contrast on
  glass, and explicit reduced-transparency handling. Currently **forbidden** —
  the shipped UI is opaque tonal surfaces.
- **Hero glow + rotating conic sheen**: proposed ambience; currently removed (the
  hero uses an accent wash).
- **Map water shimmer / 150 px light band**: proposed; removed with the zone
  ring. Maps are static raster tiles.
- **Quality tiers (Off/Balanced/High)** and `rune-fx`/`rune-light` integration:
  proposed research for a future effects pipeline; no tier UI ships today.
- **Compositor contract**: shipped only for the update transition
  (`HotSwapCompositor` in `src/transition.rs`, inert full-window effect slot,
  transparent fallback, worker-compiled pipeline cache, headless snapshots bypass
  capture, Reduce Motion instant cut). `rune` stays pinned to the single rev in
  `Cargo.toml`; never add a second rev or crates.io copy.

### 14.4 Performance contract (shipped paths)

- Passes are WGSL full-screen fragment shaders over Rune's drawn frame: no
  webview, no JavaScript, no CPU pixel loops for effects.
- Budget: 16.6 ms frame (p95 ≤ 16.7 ms at 60 Hz); present at 120 Hz when the
  display allows (`App::present_mode`, vsync). At rest the compositor issues no
  effect shader pass, only the frame copy used to retain the previous frame for
  the next swap. `App::pipeline_cache(true)`/prewarm keep first use from
  hitching; intensity-0 slots are culled.
- Reduced motion (`Cx::is_reduced_motion()`): loops hold at their rest pose and
  one-shots snap to end pose in the same frame; motion never carries state alone.

## 15. Information architecture (v0.2)

LUMON's discovery surfaces are designed for hundreds of thousands of businesses
and millions of products: every section is bounded, every list has an explicit
way to grow or leave, and filtering happens on the catalog index
(`src/index.rs`) before elements are built. Visual identity is unchanged —
five themes with Monochrome default, tonal elevation, 1 px hairlines, zero drop
shadows, 4 px grid.

### Home section order (Cliente Inicio)

Top to bottom inside `home-scroll`:

1. Product and business search beside the location selector. The titlebar
   command palette is labelled “Comandos” to distinguish these entry points.
2. Compact featured card (144 px) with one primary action.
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

1. **Header band** — 176 px business photo with a bottom-only scrim (no blur),
   overlaid with a 30 px "Volver" tonal capsule (top-left, CHEVRON_LEFT 14) and
   the business name in SECTION_TITLE (`on_accent` white over the scrim) with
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
edge fade. "Volver" clears `business_view` and restores the previous home/Explore
state; switching sidebar sections or profile clears it too. Storefronts exist
only for Cliente — Negocio and Courier admin never mount them.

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
  Default to the shared 212×228 minimum photo card with favorite and quick
  actions. The optional compact layout uses 300×92 minimum rows with a 64 px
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
  product/business card and the storefront banner. Overlays are limited to the
  interaction controls (heart top-right, quick-add bottom-right) and distance on
  business photos; everything else sits below the photo on the card surface.
  Scrims stay subtle (`panel` 55% → 0%) and never cover the subject.
- **Adaptive grids.** Product grids compute their column count from available
  panel width with a 208–220 px minimum card width and a 10 px gap (12 px in
  storefronts), so rows fill the width, never orphan a lone card, and reflow
  cleanly when the chat panel or filter column opens or collapses. Fixed-width
  horizontal rails (categories, businesses, picks) remain single-row.
- **One accent action per region.** Primary accent fill is reserved for the
  single main action in a region; selected filters, chips and rows use
  `accent_soft` + `accent_text` + hairline, and count/sort controls stay tonal.
  Every surface keeps tonal elevation, 1 px hairlines, 4 px grid and zero drop
  shadows.
- **Bounded first paint.** Home, search mode, storefront, Explore and every
  future section render a capped slice immediately, show the true total in the
  header, and expose "Ver todos" / "Cargar más" rather than growing the first
  paint with the catalog.
