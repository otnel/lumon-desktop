# CLAUDE.md — Lumon Desktop

Lumon Desktop is a standalone open-source Rust desktop app for LUMON
(`github.com/otnel/lumon-desktop`), built with the Rune UI framework.

Read `AGENTS.md` and `DESIGN.md` first. This file is the fast operating map.

## Mandatory skills (load before code or UI changes)

1. `lumon-desktop-design` — `.claude/skills/lumon-desktop-design/SKILL.md`
   (mirrored in `.agents/skills/`)
2. `lumon-desktop-engineering` — `.claude/skills/lumon-desktop-engineering/SKILL.md`
   (mirrored in `.agents/skills/`)

## UI/UX standard

We are obsessively, professionally UI/UX-driven. Every change must be
commercial **and** operational, 60 Hz smooth, with Rune micro-interactions
that feel deliberate. Concrete rules live in `AGENTS.md` and `DESIGN.md`.

- Themes: Monochrome dark and white are the primary themes; Color is the
  additional theme. Appearance: Sistema / Claro / Oscuro in Ajustes.
- Layout: borderless titlebar, collapsible sidebar (~20%) on the canvas, two
  floating panels split ~40/40 only when the temporary customer↔courier chat
  has an active order, otherwise one panel.
- Cards are designed for their job: fixed rhythm, image first, 2-line name
  clamp, real price, business and category, clear hit area.
- Modals dismiss only on outside click, close button, or Escape.

## Modules

- `src/main.rs` — entry, `Role`, `State`, named scenes, photo setup,
  persistence wiring, poll hook, icon embedding, app icon.
- `src/view.rs` — titlebar (sidebar toggle, command capsule, notifications
  bell, cart), collapsible sidebar (Inicio, Explorar, Pedidos, Favoritos,
  Ajustes for Cliente), profile chip, floating panels, modal mounting, toasts.
- `src/theme.rs` — `ThemeStyle`, `Appearance`, `tokens(dark, style)`, type
  scale.
- `src/home.rs` — Cliente marketplace home: hero, search, location trigger,
  product-derived categories, "Para ti" picks, product grid with
  sort/favorites/quick-add, businesses sorted by distance, Favoritos panel,
  role landings.
- `src/explore.rs` — Explorar: full-page catalog browser with search,
  category and business filters, and price sort.
- `src/deals.rs` — "Para ti" picks derived from favorites and orders (honest
  catalog fallback without history) and the session-local "Vistos
  recientemente" strip (max 8, hidden when empty).
- `src/shop.rs` — product virtual window (options from the catalog), cart,
  checkout (pickup / express delivery, SINPE Móvil, cash, disabled card),
  review, confirmation, Pedidos panel.
- `src/location.rs` — zones, haversine distance, OpenStreetMap panel with
  pins, location modal.
- `src/onboarding.rs` — first-run welcome overlay with theme / appearance
  choices.
- `src/notifications.rs` — titlebar bell capsule with unread badge and the
  notifications popover panel.
- `src/chat.rs` — temporary customer↔courier chat panel (opens only with an
  active order) with quick reply templates.
- `src/tracking.rs` — order tracking modal (status timeline, item summary,
  delivery, payment).
- `src/persistence.rs` — local prefs encode / load / autosave; skipped during
  `--snap` and `--script` runs.
- `src/palette.rs` — command palette (button + overlay).
- `src/roles.rs` — Negocio and Courier admin panels.
- `src/settings.rs` — Ajustes: theme, appearance, profile, session, shortcuts,
  data attribution.
- `src/toasts.rs` — toast queue, poll, view.
- `src/photos.rs` — `ImageCache` loading for hero, map and catalog photos.
- `src/catalog.rs` — generated catalog snapshot (never hand-edit).
- `src/icons.rs` — Lucide-geometry stroke icons + LUMON B3 Beacon mark.
- `src/view.rs` uses pre-rotated Beacon paths (canonical geometry is rotated
  180° about 256,256; do not drop it).

## Commands

```sh
cargo run --release          # smooth 60 Hz build
cargo run                    # optimized dev profile
cargo test                   # headless interaction tests
cargo run -- --snap out.png --theme dark --scene product
cargo run -- --script perf.json     # scripted frame timings
rune dev / rune bundle       # with rune-cli installed
```

Scenes: `chat`, `courier`, `merchant`, `location`, `product`, `cart`,
`payment`, `palette`, `onboarding`, `explore`, `notifications`, `tracking`,
`done`, `recent`, `color-dark`, `color-light`, `mono-dark`, `mono-light`,
`hero-1`, `hero-2`, `settings`, `favorites`.

## Open-source rules

- No secrets, tokens, personal data, internal hostnames, or private system
  references in code, comments, docs, or commits.
- License: MIT (`LICENSE`) plus the Anthropic/Claude usage restriction in
  `NOTICE.md`. Contributions must be compatible with that notice.
- `design/`, `docs/` and local scratch are git-ignored; the public design
  direction is `DESIGN.md`.
