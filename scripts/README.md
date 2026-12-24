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

## `release_manifest.mjs`

Builds and signs the update manifest used by GitHub Releases.
`.github/workflows/release.yml` runs the `build` command on `v*` tags with the
`UPDATE_SIGNING_KEY` secret (base64 PKCS8 Ed25519 DER) and publishes
`lumon-desktop.exe`, `fleet-node.exe`, `manifest.json` and `manifest.sig`.

Local invocation:

```sh
UPDATE_SIGNING_KEY=<base64-key> node scripts/release_manifest.mjs build \
  --version 0.2.0 --tag v0.2.0 \
  --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe \
  --base-url https://github.com/otnel/lumon-desktop/releases/download/v0.2.0 \
  --out dist/update
```

`node scripts/release_manifest.mjs keygen` prints a new `PUBLIC_KEY_HEX` and
`PRIVATE_KEY_BASE64`. Store the private value only as the GitHub Actions secret
`UPDATE_SIGNING_KEY` (never in the repository or shell history); update
`PUBLIC_KEY_HEX` in `src/updater/verify.rs` only when rotating keys with a new
release. The manifest is signed over its exact bytes and the app checks SHA-256
and size for every artifact before staging.
