# Scripts

Utility scripts and headless automation inputs for Lumon Desktop.

## `perf-scroll.json`

Headless scroll and navigation script for the frame-budget check. It scrolls
the Cliente home panel (`home-scroll`), switches to Explorar (`nav-1`), returns
to Inicio (`nav-0`) and scrolls again, so frames are sampled during real grid
and rail rendering.

Run it from the repository root:

```sh
cargo run -- --script scripts/perf-scroll.json
```

The headless runner uses the optimized dev profile (`cargo run`, `opt-level 1`
for this crate and `opt-level 2` for dependencies), so no window opens and
preferences are neither read nor written. Builds without the debug tooling
(`cargo run --release`) do not expose `--script`.

The run prints scripted frame timings. **The check passes only when it reports
`over budget 0`**: every sampled frame must stay inside the 16.67 ms budget for
60 Hz. A non-zero over-budget count blocks claiming UI or performance work
done; report the number instead of rounding it down.

## `gen_catalog.py`

Regenerates `src/catalog.rs` and copies the referenced photos into
`assets/photos/` from JSON exports set in `LUMON_EXPORT_DIR` (default: system
temp). `src/catalog.rs` is generated — do not hand-edit it.
