# CLAUDE.md — Lumon Desktop

This directory is the new **Lumon desktop app** (`apps/desktop`). The previous
PymesHub Tauri shell was removed on 2026-12-20; the directory starts clean.
The monorepo root remains PymesHub/LUMON shared infrastructure — root
`AGENTS.md` and `CLAUDE.md` still apply alongside this file.

## UI/UX obsession (non-negotiable)

We are obsessively, professionally UI/UX-driven. Every change must be
**commercial AND operational**, entertaining and engaged, 60 Hz smooth, with
Rune micro-interactions and animations that feel deliberately crafted — see
`AGENTS.md` in this directory for the concrete rules (SNAPPY motion, fast press
curves, uniform grids, cards designed for their function, no ragged layouts,
real D1 data, honest states, dark + light snap verification).

## Stack

- **Rust** (edition 2024), toolchain pinned in `rust-toolchain.toml` to `1.99.1`
  (matches Rune's own toolchain).
- UI: **Rune** (`github.com/anomalyco/rune`), native GPU-rendered Rust UI
  framework — no webview, no JavaScript. Pinned to rev
  `705c95710c6ed650dcb5888081542f3efbd27a1e` in `Cargo.toml`. Bump the rev
  in both places (`Cargo.toml`, `README.md`, this file) when upgrading.
- **Three separate profiles** (`Role` in `src/main.rs`): `Cliente`,
  `CourierAdmin`, `Negocio`. Each has its own sidebar nav, home panel and
  content — never mix them. Profile chip cycles roles pre-auth.
- `src/home.rs` — role-specific home content (Cliente marketplace: editorial
  hero, search, location, all 18 D1 sectors, 68 products, 6 businesses;
  Courier admin: monitoring landing; Negocio: merchant landing).
- `src/catalog.rs` — snapshot exported from Cloudflare D1 `pymhubdb`:
  18 root `category` sectors (Spanish), 6 active+listed `business` rows
  (Demo excluded), 68 active `product` rows with real `/files/:id` photos
  copied into `assets/photos/{categories,businesses,products}/`. Regenerate
  from D1 when the catalog changes.
- `src/photos.rs` — `ImageCache` loader for catalog + hero photos;
  `settle_ready` waits for decode in headless snaps.
- `src/main.rs` — `AppSpec` entry, `State`, app icon, headless test.
- `src/view.rs` — Lumon shell view (`view(&State, &mut Cx<State>) -> El`).
  Island / bento layout: borderless titlebar (`App::titlebar`), persistent
  collapsible sidebar (~20%) on the base canvas, two floating ~40/40 panels with
  tonal elevation (no shadows), capsule controls. Keep it live-patchable
  (`rune dev` patches function bodies in this file).
- `src/theme.rs` — Monochrome LUMON tokens (dark + light, black/white/gray only;
  no blue until brand colour is approved). Call sites name tokens; do not
  hardcode hex values in views.
- `build.rs` + `resources/windows/lumon.rc` — embeds `assets/icons/icon.ico`
  so the executable carries the Lumon icon; `main.rs` registers it with
  `rune::set_app_icon_resource(1)` on Windows (other platforms use
  `rune::set_app_icon`).
- `rune.toml` — dev patch paths + `[bundle]` metadata (name, id, icon).

### Commands

```sh
cargo run                              # open the app
cargo test                             # headless interaction tests
cargo run -- --snap target/lumon.png   # headless PNG (debug builds)
cargo run -- --snap target/l.png --theme light
cargo clippy
rune dev / rune bundle                 # with rune-cli installed
```

## Mandatory skills (load before any code change)

1. `principal-engineer-directive` — `.claude/skills/principal-engineer-directive/SKILL.md`
2. `pymeshub-development` — `.claude/skills/pymeshub-development/SKILL.md`

Mirrored in `.agents/skills/` for non-Claude agents. These are the
"Skills a cargar siempre" from the repository root.

## Design references

- `design/web/DESIGN.md` — LUMON Marketing & Email brand system
  (copied from `apps/web/design/DESIGN.md`).
- `design/mobile/DESIGN.md` — LUMON authenticated product direction
  (copied from repository root `DESIGN.md`).

## App icons

LUMON production logo kit lives in `assets/icons/` (source:
`~/Downloads/lumon/lumon`). Selected direction: **B3 Beacon** — white
`#FFFFFF` mark on near-black `#0A0A0B`, optional heritage purple `#32103F`.
Primary desktop app icon: `assets/icons/lumon-app-icon-1024.png` (plus the
sized PNGs, `lumon-favicon.svg`/`favicon.ico`, and SVG marks). See
`assets/icons/README.md` for the full file map and clear-space rules. Do not
rotate, outline, add gradients, or put words inside the symbol.

**Orientation gotcha:** the kit's `lumon-white.svg` / `lumon-dark.svg` paths are
stored upside down relative to the shipped icon PNGs. Canonical mark = kit paths
rotated 180° about (256,256), as in web `apps/web/client/src/components/marketing/brand-lockup.tsx`.
`src/view.rs` `BEACON` uses pre-rotated coordinates. Do not drop the rotation.

Related mobile platform contracts (not copied, read when relevant):
`apps/mobile/docs/ios-design.md`, `apps/mobile/docs/android-design.md`,
`apps/mobile/DESIGN-AUDIT.md`, and tokens in `apps/mobile/theme/tokens.ts`.

Read the relevant design file before any UI work. New desktop decisions should
not silently contradict the LUMON indigo/neutral token system.

## Repo context

- Standalone repository: `github.com/otnel/lumon-desktop` (moved out of the
  PymesHub monorepo on 2026-12-20). A copy remains at
  `pymes-saas/apps/desktop` for reference during the transition.
- Backend: Cloudflare Worker `packages/trpc-api` in the PymesHub monorepo
  (tRPC, Drizzle/D1 `pymhubdb`). This repo holds the desktop app only; it is
  not the Worker. Never commit Worker credentials or secrets here.
- Catalog (`src/catalog.rs`) is a snapshot exported from Cloudflare D1
  `pymhubdb` (18 root sectors, 25 product categories, 68 active products,
  6 active listed businesses with real coordinates, descriptions and product
  options). Regenerate it with `scripts/gen_catalog.py` against D1 when the
  catalog changes; do not hand-edit values.
- Map: static OpenStreetMap tiles for Limón stitched into
  `assets/photos/map-limon.webp` (z14, x 4411–4413, y 7734–7735, bounds in
  `src/location.rs`), attribution "© OpenStreetMap contributors" is mandatory.
- No mock data. Honest states only. Orders/cart/favorites are session-local
  until the Worker connection lands.

## Current modules

- `src/main.rs` — `Role` (Cliente / CourierAdmin / Negocio), `State`, scenes,
  app icon, `settle_ready` for photos, `rest_after`.
- `src/view.rs` — shell: titlebar (sidebar toggle + cart + native controls),
  collapsible sidebar + profile chip, floating panels, modal mounting.
- `src/home.rs` — Cliente marketplace home (accent hero with conic light,
  search, location modal trigger, product-derived categories, product grid,
  distance-sorted businesses, favorites panel), role home lands.
- `src/shop.rs` — product virtual window (real D1 options), favorites, cart,
  fulfillment (pickup / delivery), payment (SINPE, cash, card disabled),
  review, confirmation, Pedidos panel.
- `src/location.rs` — zones, haversine distance, OSM map panel with pins,
  zone pills, location modal.
- `src/photos.rs` — `ImageCache` loading for hero, map, products, businesses,
  category/product thumbnails; `settle_ready` waits for decode.
- `src/theme.rs` — LUMON light/dark color tokens (Electric Ultramarine accent,
  semantic success/warning/danger, scrim) + type scale.
- `src/icons.rs` — Lucide-geometry stroke icons + B3 Beacon mark.

