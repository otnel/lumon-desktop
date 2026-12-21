# AGENTS.md — Lumon Desktop

Read `CLAUDE.md` in this directory first. It holds the stack, mandatory skills,
design references, profiles and commerce flow.

## UI/UX directive (mandatory)

We are **obsessed** with UI/UX. Every screen and every control is judged like a
product designer's launch page that will be screenshotted and critiqued.

- **Commercial + operational together**: beautiful enough to sell, dense enough
  to run a business. Marketing warmth on the home; clarity and speed in flows.
- **60 Hz or it is a bug**: measure with the headless profiler
  (`--script target/scroll.json`) and keep `over budget 0`. Prefer optimized
  builds (`cargo build --release` or the optimized dev profile in `Cargo.toml`).
- **Micro-interactions with Rune**: SNAPPY spring colour/state transitions,
  fast ease-out press feedback (≤ 90 ms), `Transition::opacity` on mounts.
  No delayed hover curves, no whole-row scale wobble, no layout springs on large
  grids (they rebuild hundreds of nodes per frame and feel rusty).
- **Cards designed for their job**: fixed rhythm, image first, 2-line name clamp,
  real price, real business, real category, clear hit area, obvious action.
  Never ship truncated primary content.
- **Layout discipline**: uniform grids (no ragged orphan rows), consistent
  4/8/10/12/14 rhythm, radius 14/16/20, 1px hairline borders, tonal elevation,
  zero drop shadows, monochrome black/white/gray (no blue-ish accents yet).
- **Real data only** from Cloudflare D1 (`src/catalog.rs`). No fake promotions,
  no invented stats, honest empty states.
- **Three profiles never mix**: Cliente, Courier admin, Negocio.
- Verify every UI change with `cargo test` and headless `--snap` renders in dark
  and light themes before declaring it done.
