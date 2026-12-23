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

- Themes: Monochrome dark and white are the primary themes; Ultramar (`Color`),
  Esmeralda, Atardecer and Violeta are additional color themes. Appearance:
  Sistema / Claro / Oscuro in Ajustes.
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
- `src/auth.rs` — local account auth: sign-in / register / email-code verify
  screens, role selection (Cliente, Courier admin, Negocio), salted
  PBKDF2-HMAC-SHA-256 password store, `session.txt`, local `email-outbox.txt`
  verification preview, sign-out cleanup and account popover.
- `src/home.rs` — Cliente marketplace home: compact bounded sections with
  "Ver todos", hero, global search mode with recent searches, location
  trigger, category rail, "Para ti" picks, bounded product grid with
  sort/favorites/quick-add, nearby businesses sorted by distance, Recientes,
  Favoritos panel, role landings.
- `src/explore.rs` — Explorar workspace: collapsible filter column
  (hierarchical categories, searchable business selector, price and distance
  bands, sort, Favoritos), active-filter chips, honest counts and incremental
  "Cargar más" pagination.
- `src/index.rs` — shared catalog index built once with `OnceLock`: categories
  sorted by count (`CategoryInfo` with `first_idx`/sector), one-based category
  product lists, per-business product lists, accent-folded search ranking
  (`search_products`) and per-zone business/product distances +
  distance-sorted products.
- `src/storefront.rs` — dedicated business storefront page (`business_view`):
  banner and real metadata, storefront search and category chips, bounded
  product grid with load-more, back control restoring the previous section.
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
- `src/transition.rs` — update-only transition (`SwapKind::Update`, 1.7 s
  state machine, `HotSwapCompositor` full-window WGSL restart sequence with
  blackout/particles, spherical glass lens, local blur/refraction/chromatic
  aberration/prismatic arc/leaks, inert backdrop effect slot); bottom-left
  update prompt (`update_available`) accept/dismiss + post-update notice;
  navigation, profile, storefront, theme and appearance changes never mask;
  transparent fallback and Reduce Motion instant cut.
- `src/tracking.rs` — order tracking modal (status timeline, item summary,
  delivery, payment).
- `src/persistence.rs` — local prefs encode / load / autosave; skipped during
  `--snap` and `--script` runs.
- `src/palette.rs` — command palette (button + overlay).
- `src/roles.rs` — Negocio panels (Panel summary, Pedidos, Productos,
  Clientes) and Courier admin deliveries panel.
- `src/merchant.rs` — Negocio owns a local business created from the signed-in
  account and manages the merchant operations console: catalog CRUD and runtime
  catalog sync, promotions CRUD, weekly hours, locations/pause/edit business,
  team roles, order stages, analytics, and their form modals.
- `src/merchant_ui.rs` — shared Negocio visual system: page header, section
  bars, tonal cards, metric grid, badges, meta chips, info notes, buttons,
  fields and modal shell.
- `src/agency.rs` — courier admin agency dashboard bound to the signed-in
  Courier admin (`bind_owner`), editable agency name, fleet KPI tiles, live
  OpenStreetMap map refreshed every 5 minutes, courier roster, per-courier
  metrics (presence, offers accepted/denied/pending, acceptance rate,
  deliveries), local presence/recording actions, add-courier modal, rename
  modal and explicit labelled sample fleet.
- `src/catalog.rs` — bundled snapshot constants (`SNAPSHOT_BUSINESSES`,
  `SNAPSHOT_PRODUCTS`, never hand-edit) plus the runtime overlay
  (`products()` / `businesses()` / `set_local()` / `revision()`); the overlay is
  thread-local so the unified catalog stays isolated per app/test thread.
- `src/index.rs` — catalog index rebuilt lazily whenever the runtime catalog
  revision changes.
- `src/settings.rs` — Ajustes: theme, appearance, profile, session, shortcuts,
  data attribution.
- `src/auth.rs` — auth overlay and local fallback accounts (headless/tests),
  email-code verification, PBKDF2 password digests, role-bound session
  persistence, sign-out cleanup and blocking auth overlay.
- `src/cloud.rs` — Cloudflare Worker client (`https://api.pymeshub.lat`,
  `LUMON_API_URL` override): reqwest + rustls blocking HTTP on worker threads,
  Better Auth email/password/sign-up/verify/resend/sign-out, `users.me` role
  resolution, Google OAuth deep link (`pymeshub://auth/google`), Apple/passkey
  browser handoff (`pymeshub://auth/desktop?ticket=…` exchanged at
  `/auth/desktop/exchange`) and passkey capability probe. Worker polling drains
  results; bearer token is stored outside the repo in the config directory.
  `LUMON_WEB_URL` overrides the public site origin (`https://lumon.sh`).
- `src/toasts.rs` — toast queue, poll, view.
- `src/photos.rs` — `ImageCache` loading for hero, map and catalog photos.
- `src/catalog.rs` — generated catalog snapshot (never hand-edit).
- `src/icons.rs` — Lucide-geometry stroke icons + LUMON B3 Beacon mark.
- `src/view.rs` uses pre-rotated Beacon paths (canonical geometry is rotated
  180° about 256,256; do not drop it).

### State — information architecture (v0.2)

New `State` fields in `src/main.rs` for the scale-ready marketplace:

- `business_view: Option<usize>` — open storefront business index; cleared by
  the storefront back control, sidebar navigation and profile switch.
- `chat_collapsed: bool` — temporary chat collapsed to give the marketplace
  full width; restored from the titlebar `chat-expand` capsule.
- `explore_filters_open: bool` — Explorar filter column visibility.
- `explore_price: usize` — price band (0 all, 1 < ₡2.000, 2 ₡2.000–₡5.000,
  3 > ₡5.000).
- `explore_distance: usize` — distance band (0 all, 1 ≤ 1 km, 2 ≤ 3 km).
- `explore_biz_query: TextEdit` — Explorar business selector search.
- `explore_limit: usize` — incremental page size (default 24, "Cargar más").
- `storefront_query: TextEdit`, `storefront_category: usize` — storefront
  search and category chip (`0` = Todas).
- `recent_searches: Vec<String>` — session-local recent queries (trimmed,
  deduplicated, newest first, max 6).
- `merchant: merchant::MerchantState` — signed-in Negocio's local business
  (`local_businesses`, owner email), local catalog products for each business
  (name, description, category, price, availability), business setup draft and
  open product form draft.
- `agency: agency::AgencyState` — owner-bound Courier admin agency name, courier
  roster, selected courier, 5-minute refresh state (`REFRESH_SECS = 300.0`),
  manual refresh flag, rename draft and explicit sample-fleet flag.

## Commands

```sh
cargo run --release          # smooth 60 Hz build
cargo run                    # optimized dev profile
cargo test                   # headless interaction tests
cargo run -- --snap out.png --theme dark --scene product
cargo run -- --script scripts/perf-scroll.json   # scripted scroll/nav timings
rune dev / rune bundle       # with rune-cli installed
```

The perf script must report `over budget 0` (details in `scripts/README.md`).
Scenes: `chat`, `courier`, `merchant`, `location`, `product`, `cart`,
`payment`, `palette`, `onboarding`, `explore`, `notifications`, `tracking`,
`done`, `recent`, `color-dark`, `color-light`, `mono-dark`, `mono-light`,
`hero-1`, `hero-2`, `settings`, `favorites`, `update`, `signin`, `signup`,
`verify`, plus the v0.2 discovery scenes `storefront`, `search`,
`explore-filters`, `chat-collapsed`, `courier-admin` (sample agency roster),
`merchant-setup`, `merchant-catalog`, `merchant-promos`, `merchant-hours`,
`merchant-locations`, `merchant-team`, `merchant-analytics` and `signin-cloud`.

## Open-source rules

- No secrets, tokens, personal data, internal hostnames, or private system
  references in code, comments, docs, or commits.
- License: MIT (`LICENSE`) plus the Anthropic/Claude usage restriction in
  `NOTICE.md`. Contributions must be compatible with that notice.
- `design/`, `docs/` and local scratch are git-ignored; the public design
  direction is `DESIGN.md`.
