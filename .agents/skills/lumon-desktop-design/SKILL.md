---
name: lumon-desktop-design
description: Design and review LUMON Desktop UI with the project's Quiet Interface visual direction, five themes (Monocromo default, Ultramar/Color, Esmeralda, Atardecer, Violeta), token system, card anatomy, map layers, and 60 Hz Rune micro-interactions. Use before changing any screen, component, spacing, colour, typography, or motion.
---

# LUMON Desktop — design direction

LUMON Desktop is a native **source-available** commercial + operational desktop
app (MIT `LICENSE` + `NOTICE.md` restriction; not OSI-approved open source —
never call it open source). Every screen must be useful for running a real
neighborhood marketplace and beautiful enough to screenshot.

## Quiet Interface (canonical)

Vercel/opencode-inspired discipline, LUMON identity: one page title + one section title + item title + CAPTION metadata. No decorative eyebrows, accent bars, duplicate subtitles or count capsules. One accent action per region; selected = accent_soft + accent_text + hairline; hover = colour only. Empty state = title + one short line + at most one action. Geometry: panels 18, dialogs 20, popovers 16, cards 14, controls 10; buttons 44/40/32, inputs 40. Two surfaces max; `panel_border` outside, `divider` inside. Opaque `on_accent` on accent fills; hierarchy from size/weight, not alpha. Reuse `ui.rs`, `marketplace_ui.rs`, `merchant_ui.rs` instead of new one-off factories; keep all keys, honest states and reduced-motion cuts.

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

- **Main theme is Monocromo**: dark (`#0A0A0B` canvas) and white (`#EFEFEF`
  canvas / `#FFFFFF` panels). No hue in monochrome mode.
- **Additional color themes**: Ultramar (`Color`, Electric Ultramarine
  `#4166F5`), Esmeralda (mint/emerald), Atardecer (coral/terracotta) and
  Violeta (violet). All five exist in dark and light appearance (Sistema /
  Claro / Oscuro). Monocromo is the default; all five are selectable in Ajustes,
  onboarding (Mono/Ultramar + “Más temas” reveals Esmeralda/Atardecer/Violeta),
  and the palette cycle.
- Depth is **tonal only**: canvas → panel → control → control_strong, with a
  1px hairline border. **Zero drop shadows**, no glassmorphism, no neon glow,
  except the landing cover's subtle glass pills and ambient glow (see
  `DESIGN.md` 1.1 Landing cover). Glass/effects research elsewhere is proposed,
  not shipped - do not implement it on operational surfaces.
- Accent is reserved for: primary CTA, selected navigation/category/tab, active
  step, focus ring, badges that mean action, interactive highlights and the
  documented map-marker exception. Never use accent as decoration or for large
  backgrounds.
- Radii: panels 18, dialogs 20, popovers 16, cards 14, controls 10, chips pill.
  Spacing rhythm: 4/8/10/12/14/18/22.

## Layout architecture

1. Borderless 40px titlebar: sidebar toggle left; “Comandos” command capsule,
   notifications bell and cart (Cliente) before native window controls right;
   drag region; no divider.
2. Persistent collapsible sidebar (~20% width, clamp 220–320): sits directly
   on canvas, no card/border; nav pills + profile chip at bottom-left + dynamic
   version line `v{version} Hecho para Limón y el mundo` (crate version,
   currently 0.2.0).
3. Workspace panels: two floating panels (split ~40/40 when the temporary
   customer↔courier chat is open with an active order; otherwise one full
   panel), gap 10 reveals canvas.
4. Overlays are centered dialogs on `t.scrim`, radius 20, hairline border:
   product 780×540, checkout 640×560, location 660×≤680, tracking 640×600,
   onboarding 660×520, command palette 640×520. Click inside never dismisses;
   only outside click, X, or Escape.

## Profiles — never mix

- **Cliente**: Inicio, Explorar, Pedidos, Favoritos, Ajustes.
- **Courier admin**: Panel, Couriers, Entregas, Invitaciones, Incidentes,
  Reportes, Administración, Ajustes.
- **Negocio**: Panel, Pedidos, Productos, Promociones, Clientes, Horario,
  Ubicaciones, Equipo, Analíticas, Ajustes.
Each profile has its own home and content. Role-specific data only.

## Card anatomy

- **Product card** (212×228): photo 124 (rounded 14 clip), name 14/600 clamp
  2 lines, business caption (category only when it doesn't repeat the name),
  price `₡1.600` 15/700 bottom-left, options count caption bottom-right; 32 px
  favourite heart + 32 px quick-add overlays on photo; no promo badge, no price
  on the photo; fixed height.
- **Category pill** (h 40, radius 20): product-derived only; 30 px product-photo
  thumb, name 13/500, real count CHIP_SUB; selected `accent_soft` +
  `accent_text` + hairline (never a filled accent block).
- **Business card** (252): photo 110 with distance pill, name, star rating,
  category · prep · distance, address caption; click opens the storefront.
- **Picks "Para ti"** (250×92): real history only; without history the heading
  is "Descubre productos" / "Del catálogo completo."
- **Primary button**: h 44 (dialog/forms) or 40 (compact), radius 10, accent
  fill, on_accent 14/600. **Secondary**: control fill + hairline border.
  **Option pill**: h 32, radius 16, selected accent_soft + accent_text.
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
  the location modal map is interactive for every role (drag pan, wheel / +/−
  zoom, click pick with placeholder + optional reverse geocode); no hardcoded
  zone presets, zone pills, pulsing zone rings or map shimmer.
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

## Typography (Inter via Rune)

DISPLAY 34/700 lh37 tracking -0.8 · PRODUCT_TITLE 22/700 lh27 · SECTION_TITLE
17/600 lh24 · PANEL_TITLE 15/600 · CARD_TITLE 14/600 · PRICE 15/700 ·
PRICE_LG 20/700 · BODY 14/400 lh21 · NAV_LABEL 14/500 · TAB_LABEL 13/500 ·
CHIP_TITLE 13/500 · CHIP_SUB 11.5/500 · CAPTION 12/500 · EYEBROW 11/700
tracking +1.3 (uppercase, limited to existing overlines).

## Motion — 60 Hz, Rune-native

- `interactive(e)` = `motion::SNAPPY` + press curve 50/90 ms ease-out.
  No delayed hover tweens, no press_scale on wide rows/list items.
- Hover colour changes only; never layout springs on product/category grids.
- Hero: compact 144 px editorial banner with an inert accent wash + hairline;
  **no radial glow and no conic sheen**.
- Onboarding: 120 px header band has accent wash + radial glow + conic sheen
  (14 s rotation), clipped and inert.
- Skeleton shimmer for photos still decoding (`LoopSpec::slide` sweep).
- Modals: `Transition::opacity()` with 0.14–0.18 s ease-out.
- Toasts: 2.8 s, `tx.wake_after`, success/info/danger edge.
- Update transition: one-shot 1.7 s prismatic refraction wave only when the
  user accepts a verified update; Reduce Motion and CPU fallback cut instantly.
- Reduced motion is honoured by Rune; never depend on animation to convey state.

## Settings, onboarding and Fleet facts

- **Ajustes order**: Tema card (five swatches `theme-mono`, `theme-color`,
  `theme-emerald`, `theme-sunset`, `theme-violet`; Apariencia; Movimiento);
  two columns (Actualizaciones + Perfil | Seguridad with Passkeys + Sesión);
  Mapa card (Estilo del mapa; for Courier admin: Seguir a los couriers / Mover
  libremente + “Más opciones del mapa” revealing Vista inicial and Actualizar
  posiciones; then Tu ubicación); Atajos + Datos (dynamic version, “MIT + NOTICE ·
  código disponible”, credits). Reset preferences/session use a 440 px
  confirmation dialog with Cancelar focused first.
- **Onboarding**: Tema Mono / Ultramar + “Más temas” (Esmeralda, Atardecer,
  Violeta), Apariencia Sistema / Claro / Oscuro; feature rows Cerca de ti,
  Pedidos de esta sesión, Hecho para teclado.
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
checks drive Rune `Runtime` tests through `cargo test` across all five themes
and both appearances. The legacy perf script needs a catalog fixture or live
cached catalog; report any performance check not run honestly. No mock data, no fake counts, no
dead buttons, honest empty/loading/error/stale states. Project assets with
unconfirmed provenance/trademark (catalog photos, landing-hero.webp,
assets/media/*, B3 Beacon/app icons) are excluded from public credits and not
redistributed until confirmed.
