# Scripts

Utility scripts and headless automation inputs for Lumon Desktop. Current
version: `0.2.0` (root `Cargo.toml`); no `v*` tag or GitHub Release has been
published yet. See [`docs/RELEASING.md`](../docs/RELEASING.md) and
[`docs/BUILDING.md`](../docs/BUILDING.md).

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

## `release_manifest.mjs`

Builds and signs the update manifest used by GitHub Releases.
`.github/workflows/release.yml` runs the `build` command on `v*` tags with the
`UPDATE_SIGNING_KEY` secret (base64 PKCS8 Ed25519 DER), verifies the tag
matches `Cargo.toml`, and publishes `lumon-desktop.exe`, `fleet-node.exe`,
`manifest.json`, `manifest.sig`, and the required legal documents.

Local invocation (PowerShell; requires Node.js 24 and your own signing secret —
never paste a real key into shared shell history):

```powershell
$env:UPDATE_SIGNING_KEY = "<base64-key>"
node scripts/release_manifest.mjs build `
  --version 0.2.0 --tag v0.2.0 `
  --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe `
  --base-url https://github.com/otnel/lumon-desktop/releases/download/v0.2.0 `
  --out dist/update
```

The same command as a POSIX shell one-liner:

```sh
UPDATE_SIGNING_KEY=<base64-key> node scripts/release_manifest.mjs build \
  --version 0.2.0 --tag v0.2.0 \
  --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe \
  --base-url https://github.com/otnel/lumon-desktop/releases/download/v0.2.0 \
  --out dist/update
```

`0.2.0` / `v0.2.0` is the current planned first tag; no `v*` tag has been
pushed yet. The version must match `Cargo.toml` exactly (tag without the `v`),
and the workflow verifies this before building.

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
using `cargo metadata` and both lockfiles (`Cargo.lock` and
`fleet/Cargo.lock`). If a generator is added later, document its inputs and
command here, keep the review date current, and preserve the CI check that
validates the required public notice files. Excluded, unverified assets must
never be added to public credits or notices.
