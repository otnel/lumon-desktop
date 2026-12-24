# AGENTS.md — Lumon Desktop

Guidance for engineers and coding agents working in this repository. This is a
standalone open-source desktop application: `github.com/otnel/lumon-desktop`.
The desktop crate contains no server code; the optional self-hosted Fleet Node
workspace lives under `fleet/`. No credentials or private infrastructure are
checked in.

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
  Courier admin. The Courier admin's Fleet console (`src/agency_ops.rs`,
  `src/agency.rs`, `src/fleet_node/`) is enabled for non-technical admins by
  one click (`Activar Fleet Node`): the desktop fetches LUMON API issuer
  metadata, auto-provisions a local Fleet Node sidecar (admin token, tenant
  ids, loopback port, SQLite path) and auto-starts it. Developer env override
  `LUMON_FLEET_NODE_URL` + `LUMON_FLEET_ADMIN_TOKEN` remains supported:
  REST admin endpoints plus the `/fleet/v1/admin/live` WebSocket with
  `Authorization: Bearer` (token never in a URL), node-sourced map, roster,
  metrics, incidents, invites and audit, live updates, real one-time invite
  QR/code in memory only, and honest connecting/reconnecting/error states.
  Couriers are added only when an authenticated Lumon mobile session redeems
  a one-time invite via QR or code; there is no manual courier add and no
  sample fleet in product builds. Panel metrics are the Fleet Node metrics
  for those linked couriers (shifts/locations delivered through the configured node transport, OpenTunnel when enabled),
  never invented counts. Without a node the Courier admin shows honest
  "Sin servicio" / "Solo datos locales" states — never a fake connection or
  local metrics. Stale or disconnected GPS is marked offline/stale with its
  timestamp and never drawn as current. Invite tokens/QR stay in memory and are never persisted or logged. The generated admin token for a managed local node is stored only in the user config dir (never in the repo/prefs); env-supplied remote tokens stay in memory. Reports copy CSV to the clipboard with
  formula-injection mitigation (no disk/remote export). Administración uses
  toggle switches for manual retention datasets; the admin can delete
  selected retained data immediately (Fleet Node scoped purge or local
  policy). Its permission preview (`role_view`) is session-only, not
  multi-user authentication or an OS security boundary, and every action
  guard lives in Rust.
- **Honest states**: loading, empty, error and disabled states are explicit.
  The card payment method is intentionally visible but disabled.
- **Orders, cart, chat messages and addresses** are session-local until the
  order/merchant write APIs are wired. Interactive auth uses the Cloudflare
  Worker (`api.pymeshub.lat`); headless snapshots/scripts keep the local auth
  fallback. Preferences (theme, appearance, user location, sort, business, favorites,
  onboarding), merchant local catalog products, agency name and local Fleet
  console records (legacy invites, incidents, audit, retention policy and
  manual retention scope toggles) persist in the user config dir (caps: 64
  invites, 128 incidents, 256 audit events; retention clamped 7–365 days).
  Legacy manual courier/sample prefs are ignored on load. Fleet Node data and any clear-text invite token/QR stay in memory. The managed local node keeps its generated `fleet-node.json` (admin token + tenant ids) in the user config dir. Session-only state (permission preview, filters, open
  modals, drafts) is never persisted.
  Never commit tokens, OAuth secrets, or account data.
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
