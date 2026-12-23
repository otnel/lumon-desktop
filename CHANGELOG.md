# Changelog

All notable changes to Lumon Desktop are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
semantic versioning.

## [Unreleased]

### Added — update prompt and transition

- **`src/transition.rs`** — a Rune `Compositor` runs the full 1.7 s update sequence: “Reiniciando…” prompt frame, near-black canvas with subtle origin glow and particles, expanding spherical glass lens with local blur/refraction/chromatic aberration/prismatic arc and perimeter leaks, then a sharp spatial reveal. Only the new frame is transformed after blackout, so there is no crossfade ghosting or duplicated checkout/tracking content. Shell navigation, profile changes, storefront open/back, theme and appearance changes apply immediately with no mask. The compositor captures the composed frame through a full-window inert `El::effect` backdrop slot, compiles the pipeline on a worker through `Frame::gpu_handle` with Rune's pipeline cache, and falls back to Rune's default pass until ready.
- **Instant fallback and accessibility** — transparent `effect_fallback` gives CPU/no-GPU frames an instant cut; the update cuts under Reduce Motion (`Cx::is_reduced_motion` or the user override) and still shows the notice. State applies immediately and is never persisted.
- **Update prompt + notice** — when an update is available (`State::update_available`, set by the update-service hook or `LUMON_UPDATE_AVAILABLE=1` for dev), a bottom-left card reads “Actualización lista / Tus sesiones siguen activas mientras LUMON se reinicia.” with **Reiniciar** / **Después**; accepting runs the lens sequence and then shows “Interfaz actualizada / Tu sesión sigue activa.” briefly. `--scene update` snapshots the prompt.
- **Tests** — 71 headless interaction/unit tests (update-only state machine, shell changes not masking, prompt accept/dismiss, Reiniciando frame, post-update notice timing/expiry, reduce motion and persistence isolation); the scripted scroll/navigation perf check reports `over budget 0`.

### Changed — information architecture v0.2 (scale-ready)

- **Inicio** rebuilt around discovery: 144 px compact hero carousel, bounded product grid visible on first paint, bounded business strip, "Ver todas / Ver todos" hand-offs to Explorar, "Vuelve a pedir" from real session orders, unified accent-insensitive search mode that lists matching products before businesses and never shows an empty business notice ahead of results.
- **Explorar** rebuilt as a browsing workspace: collapsible filter column (hierarchical categories by sector, searchable business selector with storefront link, price intervals, distance radius, favorites, 5-way sort), adaptive result grid, active-filter chips, and incremental "Cargar más" pagination.
- **Storefront**: dedicated business page with identity banner, real distance/prep/rating, in-store search, category chips, product grid and load-more; business cards on Inicio open it.
- **Global search**: command palette records recent searches (Cliente only), shows them on the empty deck, and offers a "Ver resultados en Explorar" hand-off; catalog index adds multi-token and NFD-tolerant accent folding.
- **Collapsible chat**: collapse button in the chat header, "Mostrar chat" capsule in the titlebar, focus hand-off both ways and automatic re-open on a new order.
- **Catalog index** (`src/index.rs`): OnceLock-backed categories, business/category product lists, ranked accent-folded search and cached zone distances used before rendering.
- **Scripts**: `scripts/perf-scroll.json` committed and documented.
- **Tests**: 62 headless interaction/unit tests (index unit tests included).

## [0.1.0] — 2026-12-21

First public desktop release of the LUMON neighborhood marketplace, built in
Rust with the Rune UI framework (no webview, no JavaScript).

### Added

- **Three separate profiles** — Cliente, Courier admin and Negocio, each with
  its own sidebar navigation, home landing and panel content. Profiles never
  mix; the bottom-left profile chip cycles them and resets per-role drafts.
- **Cliente home** — hero carousel with three real slides (featured product,
  top category, nearest business), primary/secondary CTA pair, search capsule
  with clear action, location pill, single-row category rail built from the
  catalog (zero-product categories hidden), horizontal business strip sorted by
  haversine distance from the selected zone, sortable product grid with
  favorites and quick-add, "Vistos recientemente" strip (session-local, max 8),
  and "Para ti" picks derived from favorites and orders with an honest catalog
  fallback.
- **Explorar** — full-page catalog browser with accent-insensitive search,
  single-row category and business rails, equal sort pills, honest
  "N de M productos" counts, active-filter chips and empty-state reset.
- **Product window** — photo pane, description, catalog option groups
  (required/optional, price deltas), quantity stepper, computed total,
  favorites, add-to-cart disabled until required options are chosen.
- **Checkout** — cart, pickup or express delivery on an OpenStreetMap frame of
  Limón (cropped raster matched to the pin projection), SINPE Móvil or cash
  payment (card visible and disabled as "Próximamente"), review, confirmation
  with a one-shot success ring.
- **Orders and tracking** — Pedidos panel with status stages, reorder and a
  tracking modal (timeline with pulsing active stage, summary, delivery,
  payment); confirmation exposes "Copiar número" (clipboard + toast) and the
  cart footer offers "Vaciar".
- **Temporary chat** — customer↔courier panel that opens automatically only
  while an order is active, with quick reply templates and no fake history.
- **Notifications** — titlebar bell with unread badge (capped "9+"), popover
  where each row marks itself read, closes and opens the related section;
  favorite saves push a notice.
- **Hero featured card** is interactive and runs the same action as the slide
  CTA; **Favoritos** exposes "Limpiar" (panel header) and "Explorar el
  catálogo" (empty state); **Ajustes** adds "Restablecer preferencias" and a
  conditional "Restablecer" theme control.
- **Onboarding** — first-run welcome overlay with live catalog counts, theme
  and appearance choices, reopenable from Ajustes or the command palette.
- **Command palette (Ctrl/Cmd K)** — folded accent-insensitive search with
  scoring, grouped results (Acciones, Categorías, Negocios, Productos),
  keyboard hints, carousel actions and reduced-motion toggle.
- **Ajustes** — compact two-column settings: Monochrome/Color theme with real
  token swatches, Sistema/Claro/Oscuro appearance, Sistema/Reducido motion
  override (`cx.reduced_motion`), profile switch, session clearing, shortcuts
  and data attribution.
- **Persistence** — theme, appearance, motion, zone, sort, selected business,
  favorites and onboarding state saved under the user config directory;
  preferences skipped during headless snapshot/script runs.
- **Rune-native motion** — SNAPPY interactive feedback, fast press curves,
  hero conic sheen (`LoopSpec::conic_angle` 12 s), onboarding band 14 s, map
  light sheen, skeleton shimmer, active-zone pulse, tracking-dot halo, and
  one-shot confirmation sequences; every loop holds a calm pose under Reduce
  Motion.
- **Catalog snapshot** — 68 products, 25 product categories, 6 businesses and
  real option groups with bundled WebP photos; OpenStreetMap attribution stays
  visible beside every map.

### Design and engineering

- Monochrome dark and monochrome white as primary themes; Color as an
  additional theme; tonal elevation with 1 px hairlines and zero drop shadows.
- 4 px spacing grid, documented type scale, documented component contracts in
  `DESIGN.md`; 31 design rules and roadmap in `ROADMAP.md`; effects research in
  `EFFECTS.md`; hot-swap architecture notes in `AGENT-DESKTOP.md`.
- 62 headless interaction tests covering navigation, profiles, catalog
  filters, product options, checkout flow, palette actions, notifications,
  tracking, onboarding, settings, persistence, recently viewed, favorites and
  modal dismissal.
- Frame budget verified with the scripted scroll run: `over budget 0 of 264`
  frames at 60 fps, p99 CPU under 8 ms in the optimized dev profile.

### Known limitations

- No backend connection: catalog comes from the bundled snapshot; cart,
  orders, chat, favorites and recently viewed are session-local.
- Card payment is intentionally disabled until a hosted provider is
  integrated.
- Single currency (CRC) and single city (Limón, Costa Rica).

[0.1.0]: https://github.com/otnel/lumon-desktop/releases/tag/v0.1.0
