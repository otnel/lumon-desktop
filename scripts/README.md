# Scripts

Utility scripts and headless automation inputs for Lumon Desktop. Current
version: `0.5.1` (root `Cargo.toml`); official releases are published on GitHub
Releases. See [`docs/RELEASING.md`](../docs/RELEASING.md) and
[`docs/BUILDING.md`](../docs/BUILDING.md).

## `bump_version.mjs`

Updates the release version from the root `Cargo.toml` consistently across
`Cargo.lock` (workspace packages), current-version references in docs, skills
and both skill mirrors, and verifies the top `CHANGELOG.md` section.

```sh
node scripts/bump_version.mjs --check                 # validate consistency
node scripts/bump_version.mjs patch                   # 0.5.1 -> 0.5.2
node scripts/bump_version.mjs minor                   # 0.5.1 -> 0.6.0
node scripts/bump_version.mjs --version 0.6.0 --dry-run
```

Write the new changelog section (`## [X.Y.Z] - YYYY-MM-DD`) before bumping;
the script refuses to guess release notes. It never rewrites historical
releases.

## `perf-scroll.json`

Headless scroll and navigation script for the frame-budget check. It scrolls
the Cliente home panel (`home-scroll`), switches to Explorar (`nav-1`), returns
to Inicio (`nav-0`) and scrolls again, so frames are sampled during real grid
and rail rendering.

Run it from the repository root:

```powershell
cargo run -- --script scripts/perf-scroll.json
```

> Current limitation: production/dev binaries ship no bundled catalog or
> built-in scenes. The script expects `home-scroll`, so it fails with
> `script: no element with key "home-scroll"` unless a catalog fixture or live
> cached catalog is present. Do not claim `over budget 0` without a real
> successful run.

The headless runner uses the optimized dev profile (`cargo run`, `opt-level 1`
for this crate and `opt-level 2` for dependencies), so no window opens and
preferences are neither read nor written. Builds without the debug tooling
(`cargo run --release`) do not expose `--script`.

The run prints scripted frame timings. **The check passes only when it reports
`over budget 0`**: every sampled frame must stay inside the 16.67 ms budget for
60 Hz. A non-zero over-budget count blocks claiming UI or performance work
done; report the number instead of rounding it down.

## `fleet_capacity_bench.mjs`

Capacity benchmark for the local Fleet Node sidecar (Node.js 24, no npm
dependencies). It starts the real `fleet-node` binary with a temporary SQLite
database, creates ephemeral ES256 courier credentials and DPoP proofs, then
measures courier registration, admin roster latency/bytes, live WebSocket
snapshot and delta latency, burst location ingestion, and closed-loop
saturation throughput at increasing active-courier counts.

```powershell
node scripts/fleet_capacity_bench.mjs `
  --bin target/release/fleet-node.exe `
  --couriers 100,500,1000 `
  --rounds 3 --concurrency 64 --seconds 5 `
  --out fleet-bench.json
```

The JSON report contains per-courier-count latency percentiles, request rates,
error counts, live snapshot size, RSS, database size and server metrics. This
benchmark measures the Fleet Node (couriers, location writes, roster and live
fan-out); it does not exercise LUMON Core, D1, push delivery or the desktop
renderer, which have no load harness in this repository.

## `release_manifest.mjs`

Builds and signs the update manifests used by GitHub Releases (schema 1 for
existing `lumon-desktop.exe` clients and schema 2 for the native shell).
`.github/workflows/release.yml` runs the `build` command on `v*` tags with the
`UPDATE_SIGNING_KEY` secret (base64 PKCS8 Ed25519 DER), verifies the tag
matches `Cargo.toml`, and publishes `lumon-desktop.exe`, the Windows
installers, `lumon-runtime.exe`, `lumon-shell.exe`, `fleet-node.exe`,
`manifest.json`, `manifest.sig`, `manifest-v2.json`, `manifest-v2.sig`, and
the required legal documents.

## `verify_installers.ps1`

Runs the real Windows installer verification used by the main CI desktop job:
personal Inno Setup install, upgrade from the published previous release
(`0.3.0`), repair, uninstall and `pymeshub://` deep-link checks, then managed
WiX MSI install, upgrade, repair, cross-edition guards, uninstall and deep-link
checks. Both editions also verify legal files, `setup.json`/`managed.install`
metadata, bundled hashes, and that user data outside the install directories is
preserved.

Local invocation (PowerShell; requires Node.js 24 and your own signing secret —
never paste a real key into shared shell history):

```powershell
$env:UPDATE_SIGNING_KEY = "<base64-key>"
node scripts/release_manifest.mjs build `
  --version 0.5.1 --tag v0.5.1 `
  --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe `
  --runtime dist/lumon-runtime.exe --shell dist/lumon-shell.exe `
  --base-url https://github.com/otnel/lumon-desktop/releases/download/v0.5.1 `
  --out dist/update
```

The same command as a POSIX shell one-liner:

```sh
UPDATE_SIGNING_KEY=<base64-key> node scripts/release_manifest.mjs build \
  --version 0.5.1 --tag v0.5.1 \
  --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe \
  --runtime dist/lumon-runtime.exe --shell dist/lumon-shell.exe \
  --base-url https://github.com/otnel/lumon-desktop/releases/download/v0.5.1 \
  --out dist/update
```

The version must match `Cargo.toml` exactly (tag without the `v`); the examples
above use the current `0.5.1` version. The tag workflow verifies this before
building.

`node scripts/release_manifest.mjs keygen` prints a new `UPDATE_PUBLIC_KEY_HEX` and
`PRIVATE_KEY_BASE64`. Store the private value only as the GitHub Actions
secret `UPDATE_SIGNING_KEY` (never in the repository or shell history); update
`UPDATE_PUBLIC_KEY_HEX` in `src/updater/verify.rs` only when rotating keys with a new
release. The script fails closed when the secret is missing or not a valid
Ed25519 key. The manifest is signed over its exact bytes and the app checks
SHA-256 and exact size for every artifact before staging and again before
activation; artifact URLs must be HTTPS (loopback HTTP only for local tests).
See [`docs/RELEASING.md`](../docs/RELEASING.md) for rotation, rollback, and the
pre-tag checklist.

## Notice and legal documents

There is **no automated notice generator** in `scripts/` at this time.
[`ACKNOWLEDGEMENTS.md`](../ACKNOWLEDGEMENTS.md) and
[`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) are maintained manually
following the review checklist in [`docs/LICENSING.md`](../docs/LICENSING.md),
using `cargo metadata` and the root `Cargo.lock`. If a generator is added later, document its inputs and
command here, keep the review date current, and preserve the CI check that
validates the required public notice files. Excluded, unverified assets must
never be added to public credits or notices.
