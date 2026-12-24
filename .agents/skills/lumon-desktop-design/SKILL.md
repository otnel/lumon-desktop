---
name: lumon-desktop-design
description: Design and review LUMON Desktop UI with the project's visual direction, token system (Monochrome dark/white primary themes + Color theme), island/bento layout, card anatomy, and 60 Hz Rune micro-interactions. Use before changing any screen, component, spacing, colour, typography, or motion.
---

# LUMON Desktop — design direction

LUMON Desktop is a native commercial + operational desktop app. Every screen
must be useful for running a real neighborhood marketplace and beautiful
enough to screenshot.

## Quiet Interface (polish pass)

Vercel/opencode-inspired discipline, LUMON identity: one page title + one section title + item title + CAPTION metadata. No decorative eyebrows, accent bars, duplicate subtitles or count capsules. One accent action per region; selected = accent_soft + accent_text + hairline; hover = colour only. Empty state = title + one short line + at most one action. Geometry: panels 18, dialogs 20, popovers 16, cards 14, controls 10; buttons 44, inputs/secondary 40, compact 32. Two surfaces max; `panel_border` outside, `divider` inside. Reuse `ui.rs`, `marketplace_ui.rs`, `merchant_ui.rs`; keep all keys, honest states and reduced-motion cuts.

## Visual identity

- **Main themes are monochrome**: dark (`#0A0A0B` canvas) and white
  (`#EFEFEF` canvas / `#FFFFFF` panels). No hue in monochrome mode.
- **Color theme is an additional option**: Electric Ultramarine `#4166F5`
  accent on navy (`#0C1020`) for dark, cool neutral (`#F4F5F8`) for light.
  Both themes exist in dark and light appearance (System / Claro / Oscuro).
- Depth is **tonal only**: canvas → panel → control → control_strong, with a
  1px hairline border. **Zero drop shadows**, no glassmorphism, no neon glow.
- Accent is reserved for: primary CTA, selected navigation/category/tab,
  active step, focus ring, badges that mean action, interactive highlights.
  Never use accent as decoration or for large backgrounds.
- Radii: panels 16–20, cards 14, controls 14–23 (pill), chips 9–12. Spacing
  rhythm: 4/8/10/12/14/18/22.

## Layout architecture

1. Borderless 40px titlebar: sidebar toggle left; command palette button and
   cart (Cliente) before native window controls right; drag region; no divider.
2. Persistent collapsible sidebar (~20% width, clamp 220–320): sits directly
   on canvas, no card/border; nav pills + profile chip at bottom-left.
3. Workspace panels: two floating panels (split ~40/40 when the temporary
   customer↔courier chat is open with an active order; otherwise one full
   panel), gap 10 reveals canvas.
4. Overlays (product window, checkout, location, command palette) are centered
   dialogs on `t.scrim`, radius 20, border hairline. Click inside never
   dismisses; only outside click, X, or Escape.

## Profiles — never mix

- **Cliente**: Inicio (marketplace), Pedidos, Favoritos, Ajustes.
- **Courier admin**: Panel (monitoring), Couriers, Entregas, Ajustes.
- **Negocio**: Panel (merchant KPIs/catalog/orders), Pedidos, Productos,
  Clientes, Ajustes.
Each profile has its own home and content. Role-specific data only.

## Card anatomy

- **Product card** (212×240): photo 124 (rounded 14 clip), name 14/600 clamp
  2 lines, business caption, price `₡1.600` 15/700 left, category 11.5/500
  right; favourite heart + quick-add overlays on photo; fixed height.
- **Category tile** (188×84): product-derived only; first product photo
  thumbnail 40, name 13/500 clamp 2 lines, "N productos" caption; active
  accent fill + on_accent text.
- **Business card** (252): photo 110 with distance pill, name, star rating,
  category · 25 min · distance, address caption; active filter accent border.
- **Primary button**: h 44, radius 22, accent fill, on_accent 14/600.
- **Secondary**: control fill + hairline border. **Option pill**: h 32/36,
  radius 16/18, accent when selected.

## Typography (Inter via Rune)

DISPLAY 34/700 lh37 tracking -0.8 · PRODUCT_TITLE 22/700 lh27 · SECTION_TITLE
17/600 lh24 · PANEL_TITLE 15/600 · CARD_TITLE 14/600 · PRICE 15/700 ·
PRICE_LG 20/700 · BODY 14/400 lh21 · NAV_LABEL 14/500 · TAB_LABEL 13/500 ·
CHIP_TITLE 13/500 · CHIP_SUB 11.5/500 · CAPTION 12/500 · EYEBROW 11/700
tracking +1.3 (uppercase).

## Motion — 60 Hz, Rune-native

- `interactive(e)` = `motion::SNAPPY` + press curve 50/90 ms ease-out.
  No delayed hover tweens, no press_scale on wide rows/list items.
- Hover colour changes only; never layout springs on product/category grids.
- Hero: radial accent glow + slowly rotating conic sheen (`LoopSpec::rotation(12.0)`).
- Skeleton shimmer for photos still decoding (`LoopSpec::slide` sweep).
- Modals: `Transition::opacity()` with 0.14–0.18 s ease-out.
- Toasts: 2.8 s, `tx.wake_after`, success/accent/danger edge.
- Reduced motion is honoured by Rune; never depend on animation to convey state.

## Verification (mandatory for UI changes)

```sh
cargo test
cargo run -- --snap target/home.png --theme dark
cargo run -- --snap target/home-light.png --theme light
cargo run -- --snap target/color.png --theme dark --scene color-dark
cargo run -- --snap target/product.png --scene product
```

Check both monochrome themes and the Color theme. Run the perf script and
require `over budget 0` before claiming smoothness. No mock data, no fake
counts, no dead buttons, empty/loading/error states honest.
