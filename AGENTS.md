# AGENTS.md — Lumon Desktop

Guidance for engineers and coding agents working in this repository. This is a
standalone open-source desktop application: `github.com/otnel/lumon-desktop`.
It contains no server code, no credentials, and no private infrastructure.

## Project

Lumon Desktop is a native **Rust** desktop app built with
[Rune](https://github.com/anomalyco/rune) (GPU-rendered Rust UI framework,
no webview, no JavaScript). It implements the LUMON neighborhood marketplace
for three separate profiles — Cliente (Inicio, Explorar, Pedidos, Favoritos,
Ajustes), Courier admin and Negocio — with a bundled catalog snapshot,
catalog search, "Para ti" picks, product and checkout flow, order tracking,
temporary customer↔courier chat, notifications, first-run onboarding and
local preference persistence.

## Mandatory references

Read before changing code or UI:

1. `DESIGN.md` — the design direction (themes, tokens, layout, cards, motion).
2. `.agents/skills/lumon-desktop-design/SKILL.md` — UI/UX rules.
3. `.agents/skills/lumon-desktop-engineering/SKILL.md` — Rune/Rust workflow.
   (Mirrored in `.claude/skills/`.)

## Non-negotiable rules

### Product

- **Three profiles never mix**: `Cliente`, `CourierAdmin`, `Negocio`. Each has
  its own sidebar, home and content.
- **Real data only**: everything shown comes from the bundled snapshot plus
  merchant-created local businesses/products in the runtime catalog
  (`src/catalog.rs`), catalog indexes in `src/index.rs`, or session/account
  state (`State`). No fake metrics, discounts, couriers, or testimonials.
  Local merchant products are owned by the signed-in Negocio account and are
  purchasable by Cliente; courier agencies are owner-scoped to the signed-in
  Courier admin.
- **Honest states**: loading, empty, error and disabled states are explicit.
  The card payment method is intentionally visible but disabled.
- **Orders, cart, chat messages and addresses** are session-local until the
  order/merchant write APIs are wired. Interactive auth uses the Cloudflare
  Worker (`api.pymeshub.lat`); headless snapshots/scripts keep the local auth
  fallback. Preferences (theme, appearance, zone, sort, business, favorites,
  onboarding), merchant local catalog products and the local courier agency
  roster persist locally in the user config dir. Never commit tokens, OAuth
  secrets, or account data.
- **OpenStreetMap attribution** ("© OpenStreetMap contributors") must remain
  visible wherever the map is rendered.

### Design and motion

- Main themes are **monochrome dark** and **monochrome white**; the **Color**
  theme is an additional option. Both support dark and light appearance.
- Accent is for primary actions, selected navigation/categories/tabs, active
  steps, focus and interactive highlights — never decoration.
- Tonal elevation with 1 px hairline borders. Zero drop shadows, no
  glassmorphism, no neon glow, no gradient text.
- Interactive controls use Rune SNAPPY motion with fast press feedback
  (≤ 90 ms). No delayed hover tweens, no `press_scale` on wide rows, no layout
  springs on product/category grids.
- Modals dismiss only on outside click (`.modal_tx(true, …)`), close button,
  or Escape — never when clicking inside the dialog.

### Engineering

- Rust 2024, toolchain `1.99.1`; Rune pinned in `Cargo.toml`. No `unsafe`,
  no new UI framework, no icon library other than inline Lucide geometry.
- Keep element keys stable: tests and automation rely on them.
- No secrets, tokens, personal data, internal hostnames, internal database or
  table names, or references to private systems in code, comments, docs, or
  commits.
- License-compatible contributions only: MIT (`LICENSE`) with the usage
  restriction in `NOTICE.md`.

### Verification before claiming done

```sh
cargo test
cargo run -- --snap target/home.png --theme dark
cargo run -- --snap target/home-light.png --theme light
cargo run -- --snap target/color-dark.png --theme dark --scene color-dark
cargo run -- --snap target/product.png --scene product
cargo run -- --script scripts/perf-scroll.json
```

The perf check script (`scripts/perf-scroll.json`, see `scripts/README.md`)
must report `over budget 0`. Report any check you could not run.
