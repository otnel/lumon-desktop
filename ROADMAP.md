# Lumon Desktop Roadmap

Lumon Desktop is an open-source, native Rust desktop app for LUMON, a neighborhood marketplace in Limón, Costa Rica. This roadmap records what ships today and the next milestones. Dates are not promised; scope is.

## Vision

A single desktop app that is equally **commercial and operational**: customers buy from neighborhood businesses, owners run their catalog and orders, and couriers manage deliveries.

- **Fast and native**: Rust + Rune, GPU-rendered, no webview, 60 Hz SNAPPY micro-interactions, press feedback ≤ 90 ms.
- **Calm and legible**: Monochrome dark and white as primary themes, Color as the additional theme, tonal depth, zero drop shadows, Spanish-first copy.
- **Honest**: real catalog and order data only; explicit loading, empty, error and disabled states; no fake metrics, discounts, couriers or testimonials.
- **Trustworthy**: no secrets or card data in the client; sensitive actions are confirmed and attributed.

## Current state (v0.1)

- **3 profiles**: Cliente, Negocio and Courier admin, each with its own sidebar, home and content; profiles never mix.
- **Themes**: Monochrome dark and white as primary; Color as the additional theme with dark and light appearance; settings switch style and appearance.
- **Catalog snapshot**: 68 products across 25 categories and 6 businesses bundled with the app, with real option groups and photos.
- **Product window**: description, required and optional option groups with price deltas, quantity stepper, computed total and favorite toggle.
- **Cart and checkout**: pickup or express delivery, SINPE Móvil or cash payment, card visible but disabled, order review and confirmation.
- **Delivery map and favorites**: OpenStreetMap map of Limón with business pins, zone picker and attribution; favorites panel; distance-sorted businesses.
- **Desktop conveniences**: command palette (Ctrl/Cmd+K), toasts, settings for theme, appearance, profile, session and shortcuts.
- **Operations panels**: Negocio with business selector, KPIs, catalog and session orders; Courier admin with express deliveries, KPIs and courier-group state.
- **Session boundary**: cart, orders, favorites and addresses are session-local; there is no backend connection yet.

## Next (v0.2)

| Feature | Why it matters | Acceptance criteria |
|---|---|---|
| **1. Catalog and orders API** — replace bundled-only reads and order creation with a versioned marketplace API; keep the bundled snapshot as an offline seed. | Prices, availability and order IDs become shared with real businesses instead of living only in app releases. | • Catalog, business and product views load from the API with loading, empty, error and retry states; no hardcoded product rows outside the fallback snapshot.<br>• A confirmed order is created server-side and still exists after restart; a network failure never shows a confirmation.<br>• The API base URL is runtime-configurable and the repository contains no credentials or environment secrets. |
| **2. Accounts and authentication** — email and password sign-in, session refresh, sign-out and role-bound access for Cliente, Negocio and Courier admin. | Orders, addresses and operational tools belong to an authenticated person; merchant and courier panels stay restricted to their owners. | • Expired sessions refresh silently or return to sign-in with a clear Spanish message; tokens live in the OS credential store.<br>• Negocio sees only businesses it owns and Courier admin only its assigned zone; unauthorized actions are unreachable.<br>• Sign-out clears protected data from the UI and disk. |
| **3. Persisted preferences** — store theme style, appearance, selected zone and address, favorites, cart and last profile on disk. | Users return to the same working setup instead of reconfiguring every launch. | • Relaunch restores all listed preferences; a missing or corrupt file falls back to defaults without a crash.<br>• Preferences are scoped per account, so switching users never leaks cart, favorites or addresses.<br>• The storage file carries a schema version and upgrades forward without data loss. |
| **4. Order tracking events** — server-backed status timeline (confirmed, preparing, on the way, delivered) with timestamp, actor and ordering. | Customers get reliable updates and Negocio and Courier admin share one source of truth instead of local-only state. | • Order detail lists events in server order with timestamps; a focused order refreshes at least every 10 s.<br>• Out-of-order or duplicate events never move status backward; invalid transitions are rejected.<br>• When offline, the last known events remain visible with an explicit stale and retry state. |
| **5. Multi-business cart rules** — group items by business, apply per-business subtotal, delivery fee and minimum, and define pickup/delivery and split-order behavior. | Mixed-business carts are common in a neighborhood marketplace; unclear rules produce wrong totals and merchant disputes. | • The cart shows one group per business with subtotal, delivery fee and total equal to the sum of groups.<br>• Checkout blocks conflicting fulfilment, out-of-zone delivery or unmet minimums with a specific Spanish reason; the API enforces the same rules.<br>• One checkout produces one order ID per business, linked by a shared group reference. |
| **6. SINPE receipt upload** — attach payment proof at checkout, preview or replace it, and track merchant confirmation. | SINPE Móvil is the primary local payment method; proof reduces payment disputes and manual follow-up. | • Accept PNG, JPEG and PDF up to 10 MB; unsupported type or size shows an inline Spanish error before upload.<br>• Upload progress, cancel and retry work; the order remains payment-pending until a merchant confirms receipt.<br>• Negocio sees the receipt and a confirm-payment action; confirmation records timestamp and actor. |
| **7. Card payments** — enable the card checkout option through a hosted provider flow; card data never enters the app. | Completes the three payment choices already shown and serves customers who do not use SINPE or cash. | • Card is selectable only when the server advertises provider availability; otherwise it stays visibly disabled with no dead click.<br>• The app never receives or stores PAN or CVV; an order is marked paid only after server-verified payment status.<br>• Declined or cancelled payment returns to review with cart, address and total intact. |

## Then (v0.3)

| Feature | Why it matters | Acceptance criteria |
|---|---|---|
| **1. Courier live tracking** — show active delivery positions and route status on the OpenStreetMap panel while an order is out for delivery. | Dispatch and customers get accurate ETAs, and Courier admin can see which deliveries lost signal. | • Active delivery positions refresh at least every 10 s; a signal older than 30 s is labeled stale.<br>• Location sharing starts only with courier consent on an active delivery and stops on delivery or cancellation.<br>• The map supports zero, one or many couriers with honest empty states and keeps OpenStreetMap attribution. |
| **2. Chat transport** — move the temporary customer↔courier chat from session state to order-scoped message delivery with history. | The existing chat panel becomes usable across devices for real delivery coordination. | • Messages are ordered by server timestamp; failed sends show retry and never appear as delivered.<br>• Chat is available only to the two participants of an active order and is read-only after closure.<br>• Messages are plain text and never trigger commands or actions automatically. |
| **3. Push notifications** — native desktop notifications for order status, incoming chat and delivery assignment, with per-category settings. | Users working outside the app miss time-critical updates. | • Clicking a notification opens the related order or conversation; dismissing it leaves the event in the order history.<br>• Settings toggles persist and disabled categories emit no OS notification.<br>• If OS permission is denied, the app shows an honest status and keeps updates visible in Pedidos. |
| **4. Merchant catalog editor** — create, edit, publish and unpublish products, prices, option groups and availability per business. | Merchants keep their offers current without regenerating the app or waiting for a release. | • Saving validates required fields, CRC prices above zero, option deltas and at least one photo, with field-level Spanish errors.<br>• Edits stay drafts until explicit save; a "view as Cliente" preview shows the unpublished result.<br>• Publish and unpublish reflect in customer search within 5 s; changes record actor, time and fields, and past orders keep their snapshot. |
| **5. Analytics** — real sales, top products, order-status funnel and delivery-time charts for Negocio and Courier admin, filtered by date range. | Owners need evidence for staffing and stock decisions; invented metrics are never acceptable. | • Revenue and order counts match the order list for the same date range and Costa Rica timezone.<br>• Empty ranges render explicit empty states and zeros, never sample data.<br>• Every chart exposes its values as an accessible table and respects reduced-motion settings. |
| **6. Accessibility audit** — keyboard, focus, screen-reader labels, contrast, reduced motion and text scaling across all profiles and themes. | Desktop power users rely on keyboard flow, and public software must be usable by everyone. | • Every control is reachable in a logical tab order with a visible focus ring in Mono dark/white and Color dark/light.<br>• Modals trap focus and close on Escape; focus returns to the trigger on close.<br>• Contrast meets WCAG 2.1 AA (4.5:1 text, 3:1 UI); reduced motion disables non-essential loops; the audit report has zero open P1 or P2 issues. |

## Later (v1.0)

| Feature | Why it matters | Acceptance criteria |
|---|---|---|
| **1. Packaging and signing** — reproducible installers for supported desktop platforms, signed binaries, SHA-256 checksums and an SBOM. | Trustworthy downloads reduce OS warnings and let anyone verify what they run. | • CI builds release artifacts from a tagged commit and publishes matching SHA-256 checksums and an SBOM.<br>• The Windows installer is code-signed and the macOS package notarized where supported; verification steps are documented in the repo.<br>• A clean machine installs and launches to sign-in or onboarding with no missing runtime dependency. |
| **2. Auto-update** — signed update manifest, in-app release notes and install-on-restart after user approval. | Users receive fixes and features without manual reinstalls, including security patches. | • The app rejects unsigned manifests, downgrades and artifacts whose signature or hash does not match.<br>• The user can defer; restart is never forced while checkout or an active chat is open.<br>• A failed update leaves the previous version runnable and shows a retryable error. |
| **3. Multi-language** — externalized strings with Spanish (default, Costa Rica) and English, system-locale detection and an in-app language selector. | Opens the app to English-speaking users and contributors without forking the interface. | • No user-facing literals remain in UI code; switching language applies without restart and missing keys fall back to Spanish.<br>• CRC prices, dates and numbers follow locale conventions.<br>• Both locales pass snapshot and truncation checks for cards, buttons and modals. |
| **4. Offline cache** — persisted, account-scoped cache of catalog, businesses, addresses and active orders, with safe write replay. | Flaky local connections should not blank the marketplace or create duplicate orders. | • Last synced catalog and orders open without network, labeled with last-update time; writes are disabled or explicitly queued.<br>• Reconnect replay is idempotent: a retried order submission creates at most one order.<br>• The cache is cleared on sign-out, bounded by a documented size cap and stored in an OS-protected location. |
| **5. Performance budgets** — documented frame-time, startup and memory budgets enforced by CI and release snapshots. | The 60 Hz feel is a product promise and regresses easily as features land. | • Perf checks report `over budget 0` for home, grid scroll, product window, cart, checkout and tracking on reference hardware.<br>• Release cold start to interactive is ≤ 2 s; sustained grid scroll keeps p95 frame time ≤ 16.7 ms.<br>• CI blocks a release when a budget regresses, and current numbers are published in the repo. |

## Non-goals

- No webview, embedded browser shell, JavaScript runtime or move away from Rust + Rune.
- No fabricated metrics, reviews, testimonials, discounts, couriers or availability; all data traces to the API, the bundled snapshot or explicit session state.
- No card data handling, in-house payment processing or cryptocurrency payments.
- No multi-country tax, currency or logistics engine in v1.0; Limón and CRC remain the scope.
- No native mobile apps, public marketing site or merchant web dashboard in this repository.
- No autonomous agents that place orders, send messages or change catalog or pricing without explicit user confirmation.
- No silent updates, silent telemetry or background collection of contact or location data.

## Effects, shaders and rendering roadmap (Rune-native)

Grounded in the pinned Rune 0.3 checkout (`705c957`), this track upgrades LUMON Desktop from static tokens to a layered, GPU-composited surface without a webview or a second UI stack. Available at the pin: `El::linear_gradient` / `radial_gradient` / `conic_gradient` / `border_linear_gradient`, `El::backdrop_blur(BackdropBlur)`, `El::system_material(SystemMaterial::{Glass, Popover, Sidebar})` (native on macOS, opt-in on Windows 11 via `rune/windows-system-material`, Wayland compositor blur, tonal/fallback tint elsewhere), `El::effect(mark)` effect slots with `El::effect_fallback` / `El::effect_data` / `El::effect_backdrop` + `App::compositor(Compositor<S>)`, `rune-fx` (glow, pulse, fire, shimmer, sparkles, aurora, lens, distort, fills such as liquid metal, mesh gradient, waves, fluted glass) and `rune-light` (Light, Prim, LightRenderer, GlassRenderer) at the same git pin, custom WGSL compositors (worker-thread pipeline compile + pipeline cache, as in `examples/gpu-compute`), `LoopSpec` / `Sequence` / `Live` / `Tween` animation, and `canvas(Shape)` / `Path` / `LiveShape` vector shapes.

**Rules for every phase:** effects never carry state or fake data; every loop has a calm rest pose under Reduce Motion; decorative layers are `.inert()`; text stays on token surfaces and meets WCAG 2.1 AA; DESIGN.md (§6, §9, §12) is updated in the same change that introduces glass, light or effect layers. Phases ship independently; E1 and E2 need no new crate.

### Phase E1 — Motion foundations (no new dependencies)

**Deliverables**
- Animated layered gradients on the hero and onboarding band: `linear_gradient` + `radial_gradient` + `conic_gradient` with `LoopSpec::rotation` / `LoopSpec::conic_angle` and `El::live_gradient` / `El::live_conic_angle` + `Live::smooth` / `Tween`; colors come only from `theme::tokens(dark, style)` (Mono collapses to neutral intensity, Color uses ultramarine accent).
- One shared skeleton shimmer helper replacing the per-screen copies in `home.rs`, `explore.rs` and `deals.rs` (`LoopSpec::slide(1.6, …)` + `linear_gradient`), covering every product, business, category and pick thumbnail.
- Ambient hero light: two or three clipped, `.inert()` radial/conic washes behind the hero copy, bounded to the hero card alongside the 260 px conic sheen.
- Opacity transitions on every modal, dialog, popover and the command palette (`Transition::opacity()`, 0.14–0.18 s ease-out; dialogs mount instant once opaque).
- Toast progress line: a 2 px hairline inside each 44 px toast that drains across the 2.8 s lifetime (`LoopSpec::slide` or `Sequence`), matching the semantic border color.
- Reduced-motion audit of all loops: Reduce Motion holds each loop at its first readable beat; `Sequence` one-shots land on their final pose; `LoopSpec::essential(true)` is used only where a loop conveys live state.

**Acceptance criteria**
- No new entries in `Cargo.toml`; `cargo test` passes; dark, light, `color-dark` and `color-light` snapshots keep exact layout and keys, with only the intended gradient/shimmer pixels changed.
- Perf script reports `over budget 0`; resting windows tick zero frames (loops stop off-screen and when the window is hidden).
- Under Reduce Motion the hero/onboarding gradients hold still and the shimmer shows a static skeleton; toasts remain readable and still dismiss on click and after 2.8 s.

### Phase E2 — Glass and depth

**Deliverables**
- Floating chrome adopts Rune glass: dialogs (product, checkout, location, tracking, onboarding), command palette, notifications popover and toast stack use `El::system_material(SystemMaterial::Popover | Glass)` with `MaterialParams` (tint, tint_opacity, luminosity, saturation from `Tokens`) on macOS; Windows 11 opt-in Acrylic behind `rune/windows-system-material`; Wayland compositor blur where advertised.
- Cross-platform frosted layer: `El::backdrop_blur(BackdropBlur::new(sigma).saturate(…).contrast(…))` + a translucent `panel` tint and the existing 1 px hairline; this is both the in-window look on Linux/X11/opaque windows and the tonal fallback everywhere the system material is unavailable or the window is not transparent.
- Transparent-window wiring only where required (`WindowOptions::transparent(true)` on macOS, transparent DirectComposition on Windows 11), respecting `App::max_native_materials` (default 4; overflow elements draw their fallback) and `Cx::system_reduced_transparency` (solid tonal surface).
- Scope discipline: glass only on chrome and modals — never on product photos, map tiles, dense tables/lists (Negocio catalog, courier deliveries, order rows), hero copy or body text. Product layers keep their current scrim → pill → action order.

**Acceptance criteria**
- macOS shows native material on dialogs/popover; Windows 11 with the feature shows Acrylic or the documented flat tint (≥ 4.5:1) when effects are disabled; Linux/X11/headless show the tonal + blur fallback with identical layout and keys.
- Automated contrast probes over glass pass WCAG 2.1 AA (4.5:1 text, 3:1 UI) in Mono dark/white and Color dark/light; no text sits directly on raw blur.
- Zero glass on photos, map or dense tables; headless `--snap` renders the fallback; perf script reports `over budget 0` and blur regions stay scoped (no whole-window blur).

### Phase E3 — In-app shader FX (El::effect + App::compositor, rune-fx / rune-light)

**Deliverables**
- Add `rune-fx` and `rune-light` from the same Rune git pin; implement a LUMON `Compositor<State>` (`App::compositor`) that renders the app into an HDR frame, inserts `FxLayer`s at `El::effect(mark)` slots via slot-aware prepare, optionally lights the confirmation burst with `rune-light`, and resolves with dither to the window format.
- Every effect slot carries `El::effect_fallback(t.token_color)`, `El::effect_data([phase, seed, …])` when it needs a seed or trigger time, and `El::effect_bleed` for glow reach; `FxRenderer::supported` is checked first and headless/CPU builds skip the compositor entirely and draw fallbacks.
- Effects: order confirmation light burst on the check circle; onboarding ambient field in the 120 px header band; hero flowing light along the top hairline and photo edge; empty-state embers/particles in favorites, orders, search, notifications and chat empties; subtle water shimmer in the map panel and delivery map; drifting clouds behind the hero featured-product layer.
- Frame-loop gating: a layer draws only when `is_animating()` and visible; one-shots (`OneShots`, `Heat`, `Phase`) end and the window returns to idle.

**Acceptance criteria**
- Headless snapshots, CPU renderers and GPUs failing `FxRenderer::supported` render only fallback colors with unchanged layout and keys; no panic or missing element.
- One-shot confirmation burst plays once, does not replay on scroll or resize, and drops to zero GPU passes afterwards.
- All copy stays above effects and meets contrast; decorative slots are `.inert()`; map attribution stays visible; `cargo test`, four theme snapshots and `over budget 0` pass.

### Phase E4 — Custom WGSL effects

**Deliverables**
- Custom WGSL compositor pipelines (run as `El::effect` slots; `rune-gpu` + `bytemuck` at the same pin): shaders compiled on a worker thread through `Frame::gpu_handle` while the first frames draw, with a persisted pipeline cache in the app cache directory and `effect_fallback` shown until ready.
- Effects: dissolve/particle wipe (dissolve, particle_dissolve, directional_wipe, glitch, morph; 250–400 ms, with rollback path) for hot-swap UI transitions (profile/section swaps and the `rune/hot` reload boundary; see AGENT-DESKTOP.md), skipped on any input and never blocking navigation; glitch/chromatic aberration on danger (error) toasts only, 0.18–0.25 s; liquid metal sheen on premium promo cards (only when a real catalog promo exists); fire/flame for limited-time drops (GPU fire sim or flame shader, only for real catalog promos, never invented urgency); water ripple on delivery-zone selection in the location modal and checkout map.
- Budgeting: per-effect area and layer caps, off-screen and zero-opacity culling, timestamp-query summary, and quality tiers (Balanced = rune-fx only; High = sim/shockwave/custom shaders).

**Acceptance criteria**
- Worst-case overlap (confirmation burst + dissolve + zone ripple) holds ≤ 16.6 ms frame on reference hardware at 1080p, 120 Hz target on capable GPUs, and perf script reports `over budget 0`.
- First launch never blocks the first frame on shader compile; relaunch loads the pipeline cache; deleting the cache recompiles cleanly; unsupported GPU or failed compile falls back with no error UI.
- With effects Off, output matches the E2/fallback snapshots byte-for-byte; under Reduce Motion dissolve cuts to the destination, glitch is suppressed, fire settles to a still ember, ripple draws a static ring; every state still has text/icon/border.

### Phase E5 — Platform and delivery

**Deliverables**
- Platform matrix documented and implemented: macOS native system material, Windows 11 opt-in Acrylic/BackdropBrush with flat WCAG tint fallback, Linux Wayland compositor blur when available, X11/opaque/headless tonal fallback.
- Startup `RenderCaps` (adapter features/limits, storage buffers, compute, timestamp query, pipeline cache, headless/CPU boot, `FxRenderer::supported`, platform glass support) stored in `State`; effects that cannot run are replaced by fallbacks, never disabled controls.
- Ajustes → "Efectos" card (persisted with the existing preferences schema): quality Off / Balanced / High, default Balanced; Off forces the static path (E1 only); theme and appearance stay separate axes.
- Accessibility: Reduce Motion holds loops and one-shots, Reduce Transparency removes blur/glass, High Contrast forces solid surfaces, no state is conveyed by animation alone; audits cover glass and effects.
- Update DESIGN.md (glass scope, light/effect exceptions to the tonal-only rule, motion list), README and verification scenes; extend perf scripts with effect scenes and publish numbers.

**Acceptance criteria**
- Matrix verified on macOS, Windows 11, Wayland Linux and headless; each reaches a styled, readable state with no layout shift.
- Quality setting persists across restart; Off reproduces fallback snapshots; Balanced/High degrade cleanly when a capability is missing.
- Accessibility audit (v0.3 item 6) has zero open P1/P2 issues covering glass, effects and reduced motion; cold start to interactive stays ≤ 2 s; `cargo test`, `cargo clippy --all-targets`, snapshots and `over budget 0` pass.

### Effect inventory

| Effect | Where in app | Rune API / crate | Phase | Fallback | Perf risk |
|---|---|---|---|---|---|
| Layered animated gradients + conic/radial washes | Hero, onboarding band | `El::linear/radial/conic_gradient`, `LoopSpec`, `Live` | E1 | Static gradient | Low |
| Skeleton shimmer | Product, business, category, pick photo skeletons | `LoopSpec::slide`, `linear_gradient` | E1 | Flat skeleton | Low |
| Ambient hero light | Cliente Inicio hero | `radial_gradient`, `conic_gradient`, `Sequence` | E1 | Static wash | Low |
| Modal/palette opacity transitions | Product, checkout, location, tracking, onboarding, palette, notifications | `Transition::opacity` | E1 | Instant mount | Negligible |
| Toast progress line | Toast stack (`toasts.rs`) | `LoopSpec::slide` / `Sequence` on 2 px hairline | E1 | Static hairline | Negligible |
| Liquid glass / frosted surfaces | Dialogs, command palette, notifications popover, toasts | `El::system_material` (`Glass`/`Popover`/`Sidebar`), `El::backdrop_blur` | E2 | Tonal `panel`/`control` fill | Medium |
| Order confirmation light burst | Checkout "Pedido confirmado" | `El::effect` + `App::compositor`, `rune-fx` `Fx::glow`/`Fx::pulse`, `rune-light` | E3 | `effect_fallback(accent_soft)` | Medium |
| Onboarding ambient field | Onboarding 120 px header band | `rune-fx` `Fx::fill(MeshGradient)`, `Fx::aurora`, `Fx::sparkles` | E3 | `effect_fallback(accent_soft)` | Medium |
| Hero flowing light | Hero top hairline and photo edge | `rune-fx` `Fx::fill(WaveParams)`, `Fx::shimmer` | E3 | `effect_fallback(accent)` hairline | Low–Medium |
| Empty-state embers/particles | Favorites, orders, search, notifications, chat empties | `rune-fx` `Fx::sparkles`, `Fx::fire` embers | E3 | `effect_fallback(control)` tint | Low |
| Map water shimmer | Location modal and checkout delivery map panel | `rune-fx` `Fx::fill(WaveParams)` masked overlay | E3 | Static OSM raster | Low |
| Hero drifting clouds | Hero background behind featured product layer | `rune-fx` `Fx::fill(MeshGradient/Dither)` or `Fx::aurora` | E3 | `effect_fallback(panel)` | Low–Medium |
| Dissolve/particle wipe | Profile/section hot-swap; `rune/hot` reload boundary | Custom WGSL compositor + `El::effect` | E4 | Transparent fallback / instant cut | High |
| Error-toast glitch/chroma | Danger toasts only (`toasts.rs`) | `DistortParams::ChromaSplit` / custom WGSL | E4 | Normal danger toast | Low |
| Liquid metal sheen | Premium promo cards (real catalog promos only) | `rune-fx` `LiquidMetalParams` / custom sheen | E4 | `effect_fallback` promo border | Medium |
| Fire/flame effect | Limited-time drop banner (real catalog promos only) | `rune-fx` `FireParams` + `set_fire_sim` / custom WGSL | E4 | `effect_fallback(warning_soft)` | High |
| Water ripple | Delivery zone selection (location modal, checkout map) | `DistortParams::Shockwave` / custom WGSL ripple | E4 | Existing `Sequence` zone-ring pulse | Medium |
| Quality setting + capability detection | Ajustes → Efectos; app startup | `RenderCaps`, `FxRenderer::supported`, `persistence.rs` | E5 | Off → E1 static path | Negligible |

## Obsessive design specification (mathematical, symmetric, verifiable)

This section is the contract for every future visual change. If a change cannot be expressed with these numbers, it is not ready to ship. Every rule is checkable in a screenshot or a test.

### 1. Base grid and spacing system

- Base unit **u = 4 px**. Every padding, gap, margin, height and radius is an integer multiple of u (half-steps allowed only for hairlines: 1 px border, 0.5 px optical shift).
- Spacing ladder: **4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 40, 48** px. No arbitrary values outside the ladder.
- Vertical rhythm inside a section: heading → content gap **8 px**; between sections **18 px**; panel padding **14 px**; card padding **10 px** (compact) or **12 px** (settings); modal padding **16 px**.
- Horizontal symmetry: every card row uses equal horizontal padding on both sides. If left padding is 12 px, right padding is 12 px. No asymmetric insets.
- Touch/click targets: minimum **28×28 px** for icon buttons, **40 px** height for pills and primary buttons, **46 px** for search capsules. Icon-only buttons sit inside a 30–34 px capsule with at least 6 px visual breathing room.

### 2. Layout geometry

- Window minimum: **1280×800**; reference snapshot: **2560×1600 @ 2x** (logical **1280×800**).
- Titlebar height **40 px**; borderless, drag region is the full bar except interactive capsules.
- Sidebar width: `clamp(20% of window width, 220 px, 320 px)`; collapsed state is a **40 px** rail. Sidebar and both panels are separated by **12 px** canvas gutters on every side.
- Right chat panel opens only with an active order: when open, panels split 50/50 minus 6 px of gutter on each side of a **12 px** gap. When closed, the left panel fills the full content width with the same **12 px** outer gutter.
- Panel radius **18 px**, inner card radius **14 px**, nested control radius **10 px**, pill radius **height / 2** (capsule). A child radius equals parent radius minus inset when nested flush.
- Equal-height cards: in every two-card settings row both cards stretch to the same height. Section headers align on a single baseline; trailing count pills right-align to the content edge.

### 3. Symmetry invariants

1. Left gutter = right gutter = top gutter = 12 px around the canvas panels.
2. Every section header left edge aligns with the first card left edge; trailing meta right-aligns with the last card right edge.
3. Hero: copy column left pad 22 px, photo pane 38% width, overlay card offset −64 px so it straddles the photo seam by 64 px on every slide.
4. Carousel controls: counter + arrows share a 28 px row height, top-right inset 10 px; dots bottom-right inset 10 px; gap 5–6 px.
5. Icon + label vertical centering: icon box height equals line-height of adjacent label ± 1 px optical correction.
6. Buttons in a pair use the same height (40 px) and the same radius; primary has accent fill, secondary tonal fill; gap 8 px.

### 4. Typography scale

- Ratio between steps ≈ **1.125–1.2**; weights restricted to **400 / 500 / 600 / 700**.
- Display **34/38 bold**; Section title **17/600**; Panel title **15/600**; Card title **14/600**; Body **14/400**; Tab label **13/500**; Caption **12/500**; Eyebrow **11/700, tracking +1.3**; Chip sub **11.5/500**; Numeric/Price **15/700**.
- Line clamp: product names **2 lines**; business names **1 line** truncate; card meta **1 line** truncate; buttons never wrap.
- Copy budget: section headers ≤ 2 words; card captions ≤ 40 chars; settings rows ≤ 1 short sentence and no prose paragraphs; modals ≤ 1 supporting line. If a caption needs two sentences, it belongs in a tooltip or doc, not the UI.
- Numbers: CRC prices formatted `₡1.600` (dot thousands, no decimals); distances `1,2 km` (comma decimal, one digit); ratings `4,8 (12)` or `Nuevo`.

### 5. Color, tone and contrast

- Tonal elevation ladder (dark): canvas `#0A0A0B` → panel `#141415` → control `#242427` → hover `#27272A`. Light: `#EFEFEF` → `#FFFFFF` → `#F4F4F4` → `#E8E8E8`. Color theme uses the ultramarine accent `#4166F5`.
- Elevation is expressed by **tone + 1 px hairline border only**. Zero drop shadows. No blur glass panels.
- Contrast minimums: body/secondary text ≥ **4.5:1** on its surface; large display text ≥ **3:1**; icons and UI borders ≥ **3:1**; selected-pill text on accent ≥ **4.5:1**.
- Accent budget: at most **one** accent-filled element per visual region (hero primary CTA, active nav pill, selected category, active step). Everything else is tonal.
- Semantic colors (success/warning/danger/info) appear only for real state, always in the soft variant for surfaces.

### 6. Component contracts

**Hero carousel** — height 224 px; 3 slides max per rotation set (featured product, top category, nearest business); each slide has eyebrow, 2-line display title, one-line caption, primary CTA, secondary CTA, overlay card and controls. Transition is SNAPPY (≤ 180 ms) with content swap, arrow keys mirrored by clickable arrows, dots as 7 px inactive / 18×7 px active capsules. No auto-advance while a modal is open or reduced motion is on.

**Category rail** — single horizontal scroll row, never a multi-row grid, because the catalog can exceed 1,000 categories. Chip height 40 px, radius 20 px, 30 px circular thumbnail, name 13/500, count 11.5/500 muted. Gap 8 px. "Todas" first. Selected chip uses accent fill with `on_accent` count at 78% alpha. Edge fade 16 px signals overflow. Keyboard focus follows DOM order.

**Business strip** — horizontal scroll row of 252 px cards, 110 px photo, distance pill top-left, product-count pill bottom-left, name + rating row, category pill + prep/distance row, address + arrow row. Selecting a business filters the product grid immediately below; selecting again clears.

**Product card** — 212×240 px; photo 124 px with 14 px top radius; options pill top-left, heart top-right, price pill bottom-left, quick-add bottom-right; body has eyebrow category, 2-line name, 1-line business. Grid gap 10 px. Quick-add opens the product window when options exist, otherwise adds one unit with a toast.

**Product window** — 780×540 px dialog; outside-click only dismissal; photo pane + details pane split evenly; option pills wrap; quantity stepper; computed total; primary add-to-cart disabled until required groups are chosen.

**Checkout flow** — 4-step progress (Carrito → Entrega → Pago → Revisión); equal-width segments; active step accent, completed step check; review lists items, fulfilment, payment and total in that fixed order.

**Settings** — max 2 columns; 12 px gaps; rows are title + trailing pill; no explanatory paragraphs; theme card full-width with two swatches and a 3-way appearance segmented control in the title row. Target: entire Ajustes page fits 1280×800 without scrolling when the sidebar is expanded.

**Toasts** — 44 px capsules, bottom-right, gap 8, max 4, cap 2,800 ms, non-blocking.

**Modals** — scrim `t.scrim`; dialog radius 18 px; role `dialog`; Escape and outside-click close; focus returns to trigger; inner click never closes.

### 7. Motion

- Interactive curve: SNAPPY (≈ 180 ms settle) for layout/press visual feedback; press-down ≤ **50 ms**, press-up ≤ **90 ms**. No delayed hover tweens; no layout springs on grids; no `press_scale` on wide rows.
- Continuous loops (conic sheen 12 s/rev, skeleton shimmer 1.6 s) pause when the window is at rest and under Reduce Motion.
- Budget: p95 frame CPU ≤ **16.67 ms** at 60 Hz in release; `over budget 0` on the perf script; `rest_after` 60 s.

### 8. Micro-details checklist (every PR)

- [ ] Every interactive element has `key`, `role`, `label`, `focusable(true)` and `checked` when toggled.
- [ ] Hover, press and checked states exist for every clickable control; no dead hover.
- [ ] Empty states exist for search/filter combinations, favorites, orders, notifications and chat.
- [ ] Zero-product categories are hidden; counts shown are computed from the catalog, never hardcoded.
- [ ] Long names truncate or clamp without pushing siblings; 1-product and 1-category cases read singular ("1 producto").
- [ ] All icon sizes are 12–17 px in-content (max 20 px), stroke 1.75, inheriting text color; no emoji.
- [ ] Every image has a skeleton shimmer fallback; every map shows OpenStreetMap attribution.
- [ ] All copy is Spanish, sentence case, no hype; no internal system names.
- [ ] Snapshots reviewed for all 4 theme combinations (Mono dark/white, Color dark/light) and all scenes.
- [ ] `cargo test`, release build and perf script pass; over-budget frames = 0.

### 9. Scaled-catalog stress cases

- **1,000+ categories**: category rail is the only scalable layout; category selection stays O(1) render cost per visible chip; the count pill shows the true total.
- **10,000+ products**: product grid stays virtualized by row (future), sort/filter remain instant on the local snapshot.
- **Long business names (40+ chars)**: truncate in cards, wrap to 2 lines in hero overlay, never overlap badges.
- **Missing photos**: shimmer skeleton, never a broken-image glyph; overlay pills still legible.
- **Slow image load**: `settle_ready` waits up to 5 s, then renders skeletons honestly.

### 10. Order of information (home, top to bottom)

1. Hero carousel with primary CTA (one click to a real action).
2. Search + location capsule.
3. Category rail (compact, one row, scales to 1,000+).
4. Business strip (compact, one row, distance-sorted).
5. Product grid (filters apply here; sits immediately below the filters that change it so results are always visible without scrolling back up).
6. "Para ti" personalized picks (refreshes from favorites/orders; last because it is discovery, not a filter target).

Any new section must justify why it belongs above or below these anchors; filtering controls must sit directly above the content they filter.

### 11. Twenty obsessive details (next layer)

1. **Optical alignment of pills over photos.** Overlay pills on product, business and hero photos sit 8 px from the photo edge on all sides; the price pill bottom-left and quick-add bottom-right share the same bottom baseline (8 px inset). Pills never touch the photo radius curve.
2. **Consistent count language.** Every section trailing pill uses the exact same 24 px capsule (`count_pill`): chip sub 11.5/500, control fill, 1 px panel border. Counts are always real: `68 productos`, `25 categorías`, `6 negocios`, singular when 1.
3. **Header baseline grid.** Section headings use a 3 px × 34 px accent rule + eyebrow (11/700, +1.3 tracking) + title (17/600). The rule height equals eyebrow + title line-height; all section headings align to the same left x-coordinate as the first card.
4. **Search capsule parity.** Home search and command palette button share capsule geometry (height 46/30, radius half-height, 15 px left padding, 17 px search icon, 10 px icon-to-input gap). Clearing the search shows a 26 px circle clear button that never shifts the input.
5. **Location pill symmetry.** Location pill height matches search (46 px); 30 px accent-soft pin circle on the left, two-line label (11.5 muted + 13 title), 14 px chevron on the right; all three groups center vertically.
6. **Empty search state.** When filters return zero products, the empty block spans the panel width, centers vertically with 20 px padding, shows one title (15/600), one sentence (14/400 secondary), and a capsule `Limpiar filtros` that resets search, category, business and sort in one action.
7. **Favorite feedback loop.** Heart toggles fill/color immediately (danger when saved, secondary when not), push a toast (`Guardado en favoritos` / `Quitado de favoritos`), increment the sidebar Favoritos badge, and update "Para ti" picks on next render.
8. **Quick-add semantics.** Cards with option groups open the product window (`Elegir opciones` label); cards without options add one unit directly and toast `Agregado al carrito`. The button label always names the product for screen readers.
9. **Product window focus discipline.** Opening the product window from card, hero CTA, pick or palette always uses the same `ProductView::new(idx)` state; dismissal only happens on outside click, close button, or Escape — never on inner clicks.
10. **Checkout step symmetry.** The 4-step progress bar uses equal-width segments with 6 px gaps; completed steps show check icons, active step uses accent, future steps use control tone. Step labels stay on one line and truncate before wrapping.
11. **Payment honesty.** SINPE Móvil and cash are selectable; card is always visible, clearly labeled `Próximamente`, disabled with reduced opacity and no pointer action — never a dead click that looks active.
12. **Map attribution permanence.** Every map render (location modal, delivery step, tracking modal) includes the `© OpenStreetMap contributors` text in 11.5/500 secondary; pins are 20 px accent dots with 2 px panel ring so they read on any tile color.
13. **Notification badge math.** Bell badge shows 1–9 as-is and `9+` above 9; opening the popover does not auto-clear unread dots; `Marcar leídas` clears all unread states and the badge in one press.
14. **Chat presence rule.** The temporary customer↔courier chat panel renders only when `active_order.is_some()`; it never appears as a manual tab. Quick-reply templates fill the composer without sending; send is a visible, explicit action.
15. **Settings brevity budget.** No settings card contains explanatory prose; each row is icon tile 30 px + 14/600 title + trailing capsule. Copy uses one or two words per action (`Cambiar`, `Ver`, `Restablecer`, `Limpiar`, `Borrar`).
16. **Theme swatch fidelity.** Theme preview tiles are rendered with the real `theme::tokens(dark, style)` values (canvas, panel, border, accent), not approximations, so Mono and Color differences read before switching.
17. **Keyboard contract.** Ctrl/Cmd+K toggles palette, Escape closes topmost modal/palette/popover, Tab order matches visual order, Enter activates focused buttons, and every control exposes `role`, `label`, `checked` and `focusable(true)`.
18. **Motion restraint.** Only press/hover feedback (≤ 50/90 ms), the hero conic sheen (12 s/rev) and skeleton shimmer (1.6 s) animate; no bouncing, no parallax, no layout springs on grids; everything settles to rest when the window is idle.
19. **Singular/plural grammar.** Every dynamic count has explicit singular and plural branches in Spanish (`1 producto` / `N productos`, `1 categoría` / `N categorías`, `1 favorito` / `N favoritos`); prices never show decimals; distances use comma decimals.
20. **Snapshot verification matrix.** Before every release: 4 theme combinations × 16 scenes = 64 frames checked for overflow, truncation, contrast, alignment and empty states; `cargo test` green; release build `over budget 0`. Any failed frame blocks the release.

### 12. Thirty more obsessive details (shell, flows and polish)

1. **Borderless titlebar.** Height fixed at 40 px; left cluster = sidebar toggle (30 px capsule) + optional collapsed-brand Beacon (15 px) and `LUMON` wordmark; right cluster = command capsule, notifications bell, cart capsule, then OS window controls. No logo in the expanded sidebar.
2. **Sidebar rail rhythm.** Nav items are 38 px tall, radius 12 px, 10 px gap, 17 px icon, 14/500 label, 2 px × 16 px accent indicator on the active item. Active fill is `accent_soft`, inactive is transparent on canvas.
3. **Sidebar badges.** Pedidos badge = order count, Favoritos badge = favorites count; zero hides the badge; badge capsule 18 px min width, radius 9 px, accent fill when active, control-strong otherwise.
4. **Profile chip placement.** Pinned bottom-left above the `v0.1.0 · Hecho para Limón` caption; 34 px avatar circle, role label 14/600, `Cambiar perfil` 11.5 muted, trailing chevron; cycles Cliente → Courier admin → Negocio and resets selection/drafts/search.
5. **Role isolation invariant.** Switching profile replaces the entire sidebar nav, home and panel content; Cliente data (cart, favorites, orders, chat) never renders inside Negocio or Courier admin shells and vice versa.
6. **Panel gutters.** Sidebar, left panel and open right panel are separated by 12 px canvas gutters; panel radius 18 px, 1 px hairline border, no shadow. Content scrolls inside the panel, never behind the titlebar.
7. **Scroll affordances.** Vertical scroll areas use 16 px edge fades top/bottom; horizontal rails (categories, businesses, picks) rely on card clipping at the panel edge as the overflow cue; no custom scrollbar chrome.
8. **Hero photo seam.** Photo pane is exactly 38% of hero width; overlay card is 200 px wide and straddles the seam by −64 px so the card is anchored to the boundary, not floating randomly; same geometry on all 3 slides.
9. **Carousel state.** Active slide is 0..3, arrows wrap modulo 3, dots reflect `checked` state; slide content is derived from real catalog entries (featured product, top category by count, nearest business by haversine distance from selected zone).
10. **Hero copy hierarchy.** Eyebrow capsule (22 px), display title two lines max (34/38), single-line caption (14/400 secondary, max 420 px), CTA row (primary accent + secondary tonal, 40 px, gap 8), all left-aligned at 22 px.
11. **Category chip geometry.** Height 40, radius 20, left pad 5, right pad 13, gap 8, 30 px circular thumb with 1 px border, name 13/500, count 11.5/500. Selected chip flips all text to `on_accent` with count at 78% alpha.
12. **Category state coupling.** Selecting a category clears `business_filter`; selecting a business clears `category`; resetting filters clears both plus search and sort — filters never fight each other.
13. **Business card metadata.** Distance pill top-left (accent text on panel), product count pill bottom-left, name + rating on one row (rating 11.5 with star), category pill + `prep min · distance` row, address + arrow row; card width 252 px, photo 110 px, radius 14 px.
14. **Business selection visual.** Active business card border switches to accent, fill to `control_strong`, photo pill changes from product count to `Filtrando` accent capsule — three redundant cues for state.
15. **Sort controls.** Three equal pills (`Relevancia`, `Precio ↑`, `Precio ↓`) 28 px height, radius 14, gap 6; active uses accent fill + `on_accent`; sort applies to the filtered list only and resets visually when filters change.
16. **Product photo overlay stack.** Layer order: image → bottom scrim (64 px, panel 55% → 0%) → options pill (top-left) → price pill (bottom-left) → heart (top-right) → quick-add (bottom-right). No layer overlaps another at minimum card width.
17. **Cart badge.** Cart capsule in titlebar count = sum of item quantities; badge hidden at zero; capsule label reads `Carrito` with bag icon 15 px; clicking opens the cart flow directly.
18. **Orders panel.** Each order card shows order number, status pill, timestamp, item summary, total, and two actions (`Seguimiento`, `Repetir`); tracking opens the modal via `order_tracking`, reorder rebuilds a cart and toasts a confirmation.
19. **Tracking modal symmetry.** 640×600 dialog with four stacked sections: status timeline, item summary, delivery (with map when delivery), payment; footer has `Cerrar` (tonal) and `Listo` (accent) right-aligned with 8 px gap.
20. **Notifications popover.** 340×420 popover pinned under the titlebar bell, 14 px radius, 1 px border; header `AVISOS` + `Marcar leídas`; rows show kind icon in 28 px tonal circle, title 14/600, detail 12/500 secondary, unread dot 6 px accent; empty state text when no notices.
21. **Onboarding overlay.** 660×520 dialog on scrim with a clipped rotating conic hero band, three feature rows backed by real catalog counts, theme/appearance pills on `onb-*` keys, footer `Ahora no` + `Empezar`; dismiss sets `onboarding_seen` so first-run shows once.
22. **Command palette.** 640×520 dialog: 60 px search header with `Esc` keycap, groups `ACCIONES / CATEGORÍAS / NEGOCIOS / PRODUCTOS` with count badges, 44 px rows with 28 px accent-soft icon circles, max 12 results, every action closes palette and clears query.
23. **Palette dynamic actions.** Theme and appearance rows reflect current state and toggle directly; `Ir a Explorar` and `Ver introducción` map to real navigation/overlay states; row keys `cmd-{n}` remain stable in tests.
24. **Explore page.** Full-width catalog browser: search, category pill wrap, business pill wrap, price sort, and a 3-column responsive grid of 300×92 rows with 64 px thumbs, options pill, and SNAPPY interactivity; empty state offers `explore-clear`.
25. **Deals "Para ti".** Affinity score from favorites (+2) and ordered items (+1); fallback to top-2 categories when no history; top 6 picks in a horizontal scroll strip of 250×84 cards with thumbnail, name, business, price and a personalized caption pill.
26. **Negocio panel.** Business selector pills, hero banner using the real business photo, wrapped KPI tiles (products, category, prep time, rating), compact catalog grid (`mprod-{idx}`), and session order list; read-only badge makes scope explicit.
27. **Courier admin panel.** KPI tiles (assigned deliveries, active, zones), delivery cards with zone + payment pills, `courier-track-{number}` opens tracking, and an honest empty courier-group state with a `Users` icon.
28. **Persistence contract.** Autosaved prefs live in the user config dir (`prefs.txt`), encode `theme_style`, `appearance`, `zone`, `sort`, `negocio_business`, `favorites`, `onboarding_seen`; corrupt keys are ignored and clamped; snapshots/scripts never read or write prefs.
29. **Image pipeline.** All catalog photos ship as WebP in `assets/photos/{products,businesses,categories}`; `ImageCache` loads through a waker and `--snap` runs wait for `settle_ready` (max 5 s); missing images render a neutral skeleton, never a broken glyph.
30. **Verification ritual.** Every change runs: `cargo test` (28+ headless interaction tests), debug snapshots for all scenes/themes, release build, and the frame budget script requiring `over budget 0`; the commit message states what was verified and any check skipped.

### Completed log (2026-12-21)

Shipped in v0.1.0 and verified with headless tests and snapshots:

- Hero carousel (3 real catalog slides) with Pinterest-cadence CTA pair, arrows, dots, `Key::Left/Right`, compact variant under the split chat panel.
- Scalable single-row category rail (25 categories, built for 1,000+), horizontal business strip sorted by haversine distance.
- "Para ti" picks with honest fallback captions and session-local "Vistos recientemente" strip (max 8, count pill, `Limpiar`).
- Product window: catalog options, disabled state reasoning, focus flow across checkout steps, one-shot confirmation ring.
- Actionable notifications (rows mark read, close, navigate), favorite saves push notices.
- Command palette: accent-folded scored search, keyboard hints, first-row selection ring, carousel and reduced-motion actions, recent-history clear.
- Ajustes: real-token theme swatches, `Movimiento Sistema/Reducido` (`cx.reduced_motion`), `Restablecer` theme control, disabled no-op session actions.
- Rune-native motion: conic hero sheen (`conic_angle` 12 s), onboarding band 14 s, map light sheen, skeleton shimmer everywhere (home, explore, deals, roles), zone pulse, tracking-dot halo.
- Exploration polish: accent-insensitive query matching, honest "N de M productos" counts, active-filter chips, single-row category/business rails.
- Favorites-only filter on Home and Explore (plus palette action), `Vaciar` cart footer, clipboard `Copiar número` in confirmation and tracking, interactive hero overlay card, empty Favorites CTA, reset-preferences row and theme reset control.
- Persistence covers theme, appearance, motion, zone, sort, business, favorites and onboarding; 62 headless tests; scroll perf `over budget 0 of 264`.
- Local accounts + email verification (`src/auth.rs`): sign-in/register/verify screens, Cliente/Courier admin/Negocio role selection, PBKDF2-HMAC-SHA-256 password digests, local `email-outbox.txt` verification preview, session persistence/sign-out cleanup and account popover; 77 headless tests.
- Update prompt + transition (`src/transition.rs`): bottom-left "Actualización lista / Reiniciar / Después" prompt when `update_available`; accepting runs the 1.7 s worker-compiled WGSL restart sequence (blackout + origin particles, expanding spherical glass lens with local blur/refraction/chromatic aberration/prismatic arc/leaks, sharp spatial reveal) and shows the bottom-left "Interfaz actualizada / Tu sesión sigue activa." notice. Navigation, profile, storefront, theme and appearance changes apply immediately with no mask; transparent fallback, Reduce Motion cut + notice, pipeline cache, 71 headless tests, scripted perf `over budget 0`.
- Profile operations (`src/merchant.rs`, `src/agency.rs`, `src/catalog.rs`, `src/index.rs`): signed-in Negocio accounts create and own their own business and manage its catalog; local businesses and available products sync into the runtime catalog with dynamic index rebuilds so Cliente can discover and buy them. Courier admin gets an owner-scoped agency dashboard with editable name, 5-minute OSM courier map, roster, add-courier modal, per-courier presence/offers/deliveries/acceptance-rate metrics with local recording, labelled sample fleet and Entregas/Ajustes sections. 85 headless tests.
  - **Note:** the live agency map polls every 5 minutes per the desktop brief using labelled local positions (no GPS/backend connected); the future server-backed courier live-tracking item above targets ≤10 s refreshes and remains a backend follow-up.
- Cloudflare backend bridge (`src/cloud.rs`): production API `api.pymeshub.lat` (override `LUMON_API_URL`) for Better Auth email/password sign-in, registration with consent, email verification/resend, `users.me` role resolution, sign-out, catalog feed probe and provider capabilities; Google OAuth deep-link flow (`pymeshub://auth/google`), Apple OAuth and passkey browser handoff through `pymeshub://auth/desktop?ticket=…` with a short-lived attempt-bound ticket exchange, and account-menu passkey management link. 96 headless tests (1 ignored live probe verified against production).
- Merchant operations console: Negocio nav expanded to Panel/Pedidos/Productos/Promociones/Clientes/Horario/Ubicaciones/Equipo/Analíticas/Ajustes with local promotions, hours, team, location pause/edit, order stages, product SKU/inventory/featured and local category management, all persisted. 92 headless tests.

## Information architecture v0.2 (scale-ready marketplace)

The bundled snapshot (68 products, 6 businesses) stands in for a catalog of
hundreds of thousands of businesses and millions of products. v0.2 reorganizes
Cliente discovery so every surface stays bounded, scannable and fast before
the catalog moves behind paginated APIs. Visual identity does not change:
monochrome dark/white plus Color, tonal elevation, 1 px hairlines, zero
shadows.

**Deliverables**

- **Compact discovery home** — bounded sections (hero, search + location,
  category rail, "Para ti", nearby businesses, featured products, Recientes)
  each capped to a readable slice and closed with a visible "Ver todos" path
  into Explorar, instead of unbounded grids on first paint.
- **Global search** — the home search opens a search mode backed by
  `State.recent_searches` (session-local, trimmed, deduplicated, newest first,
  capped) and accent-insensitive ranking (`src/index.rs::search_products`):
  exact name → name prefix → name word-prefix → name contains → category →
  business → sector. Empty query shows recent searches; a submitted query is
  recorded; zero hits keeps an honest empty state with a clear action.
- **Explore workspace** — a collapsible filter column (`explore_filters_open`)
  with hierarchical categories (sector → category), a searchable business
  selector (`explore_biz_query`), price bands (`explore_price`: all / under
  ₡2.000 / ₡2.000–₡5.000 / over ₡5.000), distance bands (`explore_distance`:
  all / ≤ 1 km / ≤ 3 km) and sort. Active filters surface as removable chips
  beside an honest "N de M productos" count.
- **Incremental load-more pagination** — result lists render the first
  `explore_limit` rows (24) and grow in fixed steps through an explicit
  "Cargar más" control; counts always reflect the full filtered total.
- **Dedicated business storefronts** — selecting a business opens
  `src/storefront.rs` via `State.business_view`: real banner, distance,
  category, prep and rating metadata, storefront search
  (`storefront_query`), category chips (`storefront_category`, `0` = Todas),
  the business product grid with load-more and a back control that restores
  the previous section.
- **Collapsible chat** — the temporary customer↔courier chat can collapse
  (`chat_collapsed`) to hand the marketplace full width; a titlebar
  "Mostrar chat" capsule restores it while an active order still owns the
  conversation.
- **Catalog index** — `src/index.rs` builds read-only lookups once with
  `OnceLock`: categories sorted by product count with `first_idx`/sector,
  one-based category product lists, per-business product lists, folded search
  keys, per-zone business and product distances and distance-sorted products.
  Price, distance and business filters run on indices before any element is
  rendered.
- **State** — v0.2 IA fields on `State`: `business_view`, `chat_collapsed`,
  `explore_filters_open`, `explore_price`, `explore_distance`,
  `explore_biz_query`, `explore_limit`, `storefront_query`,
  `storefront_category`, `recent_searches`.

**Acceptance criteria**

- `cargo run -- --script scripts/perf-scroll.json` reports `over budget 0`
  across home scroll, Explorar navigation and return.
- No unbounded grid renders on first paint: every discovery section is capped
  and offers a path to the complete list; storefront and Explore load in
  increments of `explore_limit`.
- Folded search finds `panadería` from `panaderia`, `piña` from `pina` and
  `frappé` from `frappe`; recent searches never store blank duplicates and can
  be cleared.
- Category, business, price, distance and text filters combine; counts read
  "N de M productos" with correct singular/plural; zero results always offer
  "Limpiar filtros".
- Storefronts list only that business's products, keep element keys stable and
  never leak into Courier admin or Negocio; all four theme combinations and
  the new v0.2 scenes snap without overflow.

**Follow-ups**

- **Full row virtualization** — replace bounded slices and load-more with
  row-virtualized grids once a result set exceeds a few thousand rows.
- **Cursor pagination API** — move from local `explore_limit` slicing to
  server cursors (`cursor`, `limit`, total count) when the catalog API lands.
- **Lazy bounded image cache** — decode photos on demand under a size/LRU cap
  instead of eagerly decoding the catalog at startup.
- **Indexed search service** — move folded search, facets and geo ranking
  behind a versioned search endpoint once the catalog leaves the bundled
  snapshot.
