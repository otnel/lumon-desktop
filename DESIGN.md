# LUMON Desktop — Design Direction

This is the canonical design specification for the Lumon Desktop app. All
screens, components, tokens and motion rules live in `src/theme.rs`,
`src/view.rs` and the feature modules named below. If code and this document
disagree, fix one of them in the same change.

## 1. Brand position

LUMON is a contemporary neighborhood marketplace connecting customers, local
businesses and delivery partners. The desktop app is a **commercial +
operational** product: warm enough to sell, dense enough to run a business.

- Brand mark: **B3 Beacon** — two symmetric solid panels, canonical geometry
  rotated 180° about (256, 256), white on near-black `#0A0A0B` (see
  `assets/icons/`, `src/icons.rs` `BEACON`).
- No words inside the mark; no gradients, outlines, or rotation of the mark.
- Iconography: inline Lucide-geometry stroke icons only, 1.75 stroke,
  `currentColor`, 11–20 px in UI, 26–56 px for empty-state glyphs.

## 2. Themes

Three user-selectable styles in Ajustes (`src/settings.rs`):

| Style | Role |
|---|---|
| Monocromo (default) | Main theme. Black/white/grey only, dark and white. |
| Color | Additional theme. Electric Ultramarine `#4166F5` accent on navy / cool neutral. |

Appearance is independent: `Sistema` (follow OS), `Claro`, `Oscuro`. `State`
holds `theme_style: ThemeStyle` and `appearance: Appearance`; `view.rs` resolves
`dark` and calls `theme::tokens(dark, style)`.

### 2.1 Monochrome — dark (primary)

| Token | Value | Use |
|---|---|---|
| canvas | `#0A0A0B` | window ground, sidebar |
| panel | `#141415` | floating panels, modals, toasts |
| panel_border | `#242427` | 1 px hairline |
| control | `#1C1C1E` | capsule tracks, chips, inputs |
| control_strong | `#27272A` | selected/hover capsule tone |
| text / text_secondary | `#F5F5F5` / `#A1A1A6` | copy hierarchy |
| accent | `#F5F5F5` | primary fill, selected pill |
| on_accent | `#0A0A0B` | text on accent |
| accent_text / accent_soft | `#F5F5F5` / white 8% | active nav, subtle chips |

### 2.2 Monochrome — white

| Token | Value |
|---|---|
| canvas / panel | `#EFEFEF` / `#FFFFFF` |
| panel_border / control / control_strong | `#E2E2E2` / `#F4F4F4` / `#E8E8E8` |
| text / text_secondary | `#0A0A0B` / `#616161` |
| accent / on_accent | `#0A0A0B` / `#FFFFFF` |
| accent_text / accent_soft | `#0A0A0B` / `#0A0A0B` 6% |

### 2.3 Color — dark and light

| Token | Dark | Light |
|---|---|---|
| canvas | `#0C1020` | `#F4F5F8` |
| panel | `#161B2E` | `#FFFFFF` |
| panel_border | `#2B3350` | `#D9DDE7` |
| control / control_strong | `#1E2539` / `#2C3654` | `#EEF0F6` / `#E2E7F8` |
| text / secondary | `#F5F5F0` / `#BCC3D8` | `#111525` / `#5D6374` |
| accent / hover / press | `#4166F5` / `#5B7CFF` / `#3354DB` | `#4166F5` / `#365BE3` / `#2B4CC4` |
| accent_text / accent_soft | `#A5B5FF` / blue 18% | `#365BE3` / `#E8EDFF` |
| success / warning / danger | `#34D399` / `#F59E0B` / `#F87171` | `#047857` / `#B45309` / `#B91C1C` |
| info | `#60A5FA` | `#2563EB` |
| scrim | `#05070F` 68% | `#0A0D18` 55% |

Rules: accent only for primary CTA, selected nav/category/tab, active step,
focus, interactive highlights. Semantic colours only for real status. Depth is
tonal; **zero drop shadows**.

## 3. Typography (Inter)

| Style | Size / weight / line | Use |
|---|---|---|
| DISPLAY | 34 / 700 / 37, tracking -0.8 | hero headline |
| PRODUCT_TITLE | 22 / 700 / 27 | product window title |
| SECTION_TITLE | 17 / 600 / 24 | section headers |
| PANEL_TITLE | 15 / 600 / 20 | panel titles, card titles in modals |
| CARD_TITLE | 14 / 600 / 19 | product/business names |
| PRICE / PRICE_LG | 15/700 · 20/700 | prices, totals |
| BUTTON | 14 / 600 / 20 | primary/secondary buttons |
| BODY | 14 / 400 / 21 | copy |
| NAV_LABEL / TAB_LABEL | 14/500 · 13/500 | navigation, pills |
| CHIP_TITLE / CHIP_SUB | 13/500 · 11.5/500 | chips, captions |
| CAPTION | 12 / 500 / 16 | metadata |
| EYEBROW | 11 / 700 / 14, tracking +1.3 | uppercase overlines |

## 4. Layout architecture

- **Titlebar**: 40 px, borderless, no divider. Left: sidebar toggle. Right:
  command palette button, cart capsule (Cliente), native window controls over
  the trailing inset. Whole bar is a drag region; buttons opt out.
- **Sidebar**: ~20% of window width (clamp 220–320), sits on canvas with no
  card or border. Nav pills 36 px, radius 10, icon 17 + label. Bottom-left:
  profile chip (48 px capsule, avatar + role name + "Cambiar perfil").
  Collapsing hides it instantly; panels expand.
- **Panels**: radius 16, 1 px hairline, padding 14, gap 12; panels row gap 10,
  outer padding 12. With an active order + Cliente, the temporary
  customer↔courier chat opens as a second panel (40/40 split) and disappears
  when the order is gone.
- **Modals**: centered dialog on `t.scrim`, radius 20, hairline border.
  Product window 760×520 (photo left 42%, scroll body, footer), checkout
  640×560, location 620×580, command palette 620×460. Dismiss only on outside
  click, close button, or Escape.

## 5. Core components

### Hero (Cliente home)
216 px card: left copy column (accent pill "LUMON · LIMÓN", DISPLAY headline,
body, Delivery/Recoger chips), right 40% brand photo; ambient radial accent
glow + slowly rotating conic sheen (`LoopSpec::rotation(12.0)`) clipped by the
card; subtle diagonal accent wash in Color theme.

### Categories
Derived from the catalog — only categories with ≥1 product. Uniform tiles
188×84 (5 columns at desktop width), 14 radius, 40 px product-photo thumb,
name clamp 2 lines, "N productos" caption. Active tile uses accent fill with
on-accent text. "Todos" pill sits in the section header.

### Product card
212×240 fixed. Photo 124 (skeleton shimmer while decoding), favourite heart
(top-right) and quick-add plus (bottom-right) overlays; name clamp 2 lines,
business caption, price bottom-left, category bottom-right. Click opens the
product window; quick-add adds directly when there are no options, otherwise
opens the product window. Sort pills (Relevancia / Precio ↑ / Precio ↓) live
in the section header.

### Business card
252 wide. Photo 110 with real-distance pill (from selected zone), name, star
rating, "category · prep min · distance", address. Click toggles a product
filter for that business; active state uses accent border and "Filtrando"
badge. Sorted by real distance to the selected zone.

### Product window
Photo pane + scrollable info: eyebrow category, business, PRODUCT_TITLE name,
description, option groups from the catalog (required badge, single/multi
pills with `+₡delta`), quantity stepper, total (including option deltas),
"Agregar al carrito" (accent primary) or disabled hint "Elige una opción".
Header: favourite heart + close.

### Checkout
Four visible steps with a 4-segment progress bar: cart (item rows, quantity
stepper, remove, subtotal) → fulfilment (pill selector: Recoger en el local /
Delivery express; delivery shows address input, zone pills, OSM map with
pins) → payment (SINPE Móvil with name/phone/reference fields, Efectivo, and
Tarjeta shown disabled as "Próximamente") → review (items, fulfilment,
payment, subtotal/envío/total) → confirmation (check badge, order number,
summary, map for delivery, next steps). Confirmed orders appear in Pedidos
with a status timeline and "Volver a pedir"; the active order opens the
temporary chat.

### Location modal
OpenStreetMap raster of Limón with business pins (tooltips), selected-zone
pin with ring, zone pills, address/reference field, coordinate summary and
"Usar esta ubicación". Attribution "© OpenStreetMap contributors" always
visible next to the map.

### Toasts
Bottom-right stack, max 4, 2.8 s auto-dismiss, 40 px capsule with semantic
dot and border (success / info / error). Used for add-to-cart, favourites,
reorder, location and session actions.

### Command palette
Ctrl/Cmd+K or titlebar "Buscar… Ctrl K". Filtered list: Acciones (go to
sections, open cart, change location, cycle profile), Categorías, Negocios,
Productos. 12 rows max; clicking an entry navigates and closes.

## 6. Motion (60 Hz)

- `interactive(el)` = `motion::SNAPPY` + press curve 50/90 ms ease-out.
  No delayed hover tweens, no `press_scale` on wide rows, no layout springs on
  large grids.
- Hover feedback is colour/overlay only; press feedback ≤ 90 ms.
- Photo fallbacks use a looping shimmer sweep; hero uses the rotating conic
  sheen. Neither blocks content visibility in headless snapshots.
- Modal and toast mounts use opacity transitions (140–180 ms ease-out).
- Rune honours Reduce Motion; never rely on animation alone to communicate.

## 7. Copy and tone

- Spanish, sentence case, concrete operational verbs ("Agregar al carrito",
  "Recoger en el local", "Volver a pedir").
- No hype or AI-magic copy. Prices in CRC with `₡` and dot thousands
  (`₡1.600`, `₡22.000`).
- Empty states say what will appear and how to act, never fake content.

## 8. Accessibility and verification

- Every control sets `role`, `label`/text, `focusable(true)`; selected pills
  use `checked`; modals close on Escape; tooltips via `.help(...)`.
- Verify each UI change with `cargo test` plus headless snapshots for Mono
  dark, Mono light, Color dark and Color light, and keep the perf script at
  `over budget 0`.
