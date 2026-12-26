# Building

This guide covers building, running, and verifying LUMON Desktop and the Fleet
Node sidecar from a source checkout. The supported development and release
path is **Windows x64**. Linux and macOS are not supported release targets.

## Prerequisites

Install these before the first build:

1. **Rust `1.99.1`** via `rustup`. `rust-toolchain.toml` pins the channel and
   requests `clippy` and `rustfmt`; `cargo` will select it automatically inside
   the repository.
2. **Visual Studio C++ build tools** with the MSVC linker and a Windows 10/11
   SDK. Rust needs the MSVC linker, and this project needs `rc.exe` from the
   Windows SDK to compile `resources/windows/lumon.rc` for the embedded app
   icon.
3. **Git**, to fetch the pinned Rune dependency.
4. **Node.js 24** only if you build/sign a release manifest locally; the
   release workflow uses Node 24 for `scripts/release_manifest.mjs`. Node is
   not needed to run the app.
5. **Optional:** the Rune CLI, pinned to the same Rune revision:

   ```sh
   cargo install --git https://github.com/anomalyco/rune --rev 705c95710c6ed650dcb5888081542f3efbd27a1e rune-cli
   ```

   `rune dev` and `rune bundle` need this CLI. Normal `cargo` builds do not.

### Pinned toolchain details

- Desktop crate: Rust edition 2024, `Cargo.toml` package `lumon-desktop`;
  Rune is pinned to the git revision
  `705c95710c6ed650dcb5888081542f3efbd27a1e`.
- Fleet workspace (`fleet/`): Rust edition 2021, its own `Cargo.lock`, and
  four crates: `fleet-protocol`, `fleet-node`, `fleet-transport`, and
  `fleet-cli`. `fleet-transport` pins `opentunnel = "=0.6.2"`.
- The desktop depends on `fleet/crates/fleet-protocol` by path and uses the
  shared Fleet DTO/protocol helpers. Keep the desktop and Fleet workspace from
  the same checkout revision.
- The desktop and every Fleet crate use `#![forbid(unsafe_code)]`.

## Build and run

From the repository root:

```powershell
# Fastest smooth build for use (recommended)
cargo run --release

# Optimized dev profile (crate opt-level 1, dependencies opt-level 2)
cargo run
```

`cargo run --release` produces `target\release\lumon-desktop.exe`. The release
workflow uses `--locked` builds; use `cargo build --release --locked` and the
matching locked Fleet build when reproducing a release, and commit lockfile
changes.

For the Courier admin Fleet console, build the sidecar as well:

```powershell
cargo build --release --manifest-path fleet/Cargo.toml -p fleet-node
```

The sidecar is written to `fleet\target\release\fleet-node.exe`. Build the
operator CLI too when you want `fleet.exe`:

```powershell
cargo build --release --manifest-path fleet/Cargo.toml -p fleet-cli
```

The managed local node looks for `fleet-node.exe` in this order:

1. `LUMON_FLEET_NODE_BIN`, if set and the file exists;
2. next to the running `lumon-desktop.exe`;
3. one directory above the running executable;
4. `fleet\target\release` or `fleet\target\debug` in the current executable's
   ancestors (development convenience).

For packaged builds, place `fleet-node.exe` beside `lumon-desktop.exe`.
Without the sidecar or a remote node, the Courier admin shows its honest
**Sin servicio / Solo datos locales** state.

## Development overrides

All overrides are optional and read from the process environment **only in
debug builds** (`cfg!(debug_assertions)`). Release builds ignore every
`LUMON_*` variable below and always use the production API, web origin,
bundled updater URLs and standard install root, so inherited environment
variables cannot redirect a distributed build. Never commit tokens, signing
keys, or account data.

| Variable | Effect |
|---|---|
| `LUMON_API_URL` | Overrides the LUMON API base URL (default `https://api.pymeshub.lat`). |
| `LUMON_WEB_URL` | Overrides the public web origin (default `https://lumon.sh`) used for Apple/passkey handoffs and the passkey security link. |
| `LUMON_FLEET_NODE_URL` | Remote Fleet Node base URL (or full `/fleet/v1/admin/live` WebSocket URL). Must be paired with the token below. |
| `LUMON_FLEET_ADMIN_TOKEN` | Fleet admin bearer token for the remote override. Keep it out of URLs, files, and logs; it is memory-only. |
| `LUMON_FLEET_NODE_BIN` | Explicit path to `fleet-node.exe` for managed local activation. |
| `LUMON_UPDATE_MANIFEST_URL` | Updater test/dev manifest URL. Defaults to `https://github.com/otnel/lumon-desktop/releases/latest/download/manifest.json`. |
| `LUMON_UPDATE_SIGNATURE_URL` | Updater test/dev signature URL. Defaults to the manifest URL with `manifest.sig` next to it. |
| `LUMON_UPDATE_INSTALL_ROOT` | Overrides `%LOCALAPPDATA%\Lumon` for updater tests/development. |
| `LUMON_UPDATE_AVAILABLE` | Development prompt flag for the update UI. Not a substitute for a verified update. |
| `LUMON_EXPORT_DIR` | Input directory for `scripts/gen_catalog.py`; not needed at runtime. |

Example: point the desktop at a locally running node for manual bridge work
(only if you already have a node token; do not paste real secrets into shared
shell history):

```powershell
$env:LUMON_FLEET_NODE_URL = "http://127.0.0.1:8788"
$env:LUMON_FLEET_ADMIN_TOKEN = "<local-node-admin-token>"
cargo run
```

For manual Fleet Node setup, configuration variables, and OpenTunnel/TLS
details, see [Self-hosting](SELF_HOSTING.md). The one-click managed path does
not need environment variables: the desktop writes
`%APPDATA%\lumon-desktop\fleet-node.json`, starts the sidecar, and connects to
it on loopback with OpenTunnel as the managed default transport.

## Local file locations on Windows

| Path | Contents |
|---|---|
| `%APPDATA%\lumon-desktop\prefs.txt` | Local preferences and local merchant/legacy Fleet records. |
| Windows Credential Manager (`lat.pymeshub.desktop` / `api-bearer`) | API bearer token, encrypted by Windows for the signed-in user. Legacy `cloud-token.txt` is migrated once and deleted. |
| `%APPDATA%\lumon-desktop\fleet-node.json` | Managed local node config, including local admin token and optional Core ingest token. Protect this file. |
| `%APPDATA%\lumon-desktop\fleet-node.sqlite3` | Managed node SQLite DB (plus WAL/SHM while running). |
| `%APPDATA%\lumon-desktop\fleet-node.log` | Managed node process output. |
| `%APPDATA%\lumon-desktop\opentunnel-data\` | Stable managed OpenTunnel identity/state. |
| `%APPDATA%\lumon-desktop\map-cache\` | Persisted public raster map tiles. |
| `%APPDATA%\lumon-desktop\accounts.txt`, `session.txt`, `email-outbox.txt` | Local fallback auth store used by headless snapshots and tests. |
| `%LOCALAPPDATA%\Lumon\` | Versioned install root used by the signed updater: root launcher, `update-state.json`, `versions\<version>\`, `staging\`, `update.log`. |

`%APPDATA%` is the roaming user app-data folder; `%LOCALAPPDATA%` is the local
app-data folder. The updater's install root is intentionally separate from
config, SQLite databases, and sessions so updates do not touch user data.
`cargo run` does not read or write preferences or accounts during `--snap` or
`--script` runs, and headless runs keep deterministic local state.

## Tests and verification

Run the desktop tests and the Fleet workspace tests from the repository root:

```powershell
cargo test
cargo test --manifest-path fleet/Cargo.toml
```

The desktop suite covers headless interaction tests, auth/local fallback,
merchant and Fleet bridge logic, map/tile helpers, and updater
manifest/signature, staging, tamper, and rollback tests. The Fleet suite uses a
real listener, in-memory/file SQLite, and ephemeral P-256 keys generated at
runtime; no production keys or secrets are committed. Some tests are ignored
by default (for example, live-service probes); report any ignored or unrun
checks rather than claiming full coverage.

Optional lint pass:

```powershell
cargo clippy --all-targets
cargo clippy --manifest-path fleet/Cargo.toml --all-targets
```

### Headless snapshots and perf

Debug/dev builds (`cargo run`, not `cargo run --release`) expose the Rune
headless tooling. Common checks:

```powershell
cargo run -- --snap target/home.png --theme dark
cargo run -- --snap target/home-light.png --theme light
cargo run -- --snap target/color-dark.png --theme dark --scene color-dark
cargo run -- --snap target/product.png --scene product
cargo run -- --script scripts/perf-scroll.json
```

- `--snap <png>` renders a frame; `--theme dark|light`, `--scene <name>`,
  `--size WxH`, and `--tree` are also available in dev builds.
- `--script <json>` plays a scripted scroll/navigation run and prints frame
  timings. The performance check **passes only when it reports
  `over budget 0`** (every sampled frame within the 16.67 ms budget for
  60 Hz). See [scripts/README.md](../scripts/README.md).
- The release profile does not expose `--script`. If a check was not run,
  state that explicitly.
- Available scenes and current feature notes are listed in
  [README.md](../README.md) and [CHANGELOG.md](../CHANGELOG.md).

## Packaging notes

- `rune bundle` (with the optional Rune CLI) is the README's local bundling
  path; bundle metadata is in `rune.toml` (`[bundle]`, app id
  `com.lumon.desktop`, icon under `assets/icons/`).
- The GitHub release workflow (`v*` tags) builds `fleet-node.exe` and
  `lumon-desktop.exe` with `--locked`, produces and verifies
  `manifest.json` + `manifest.sig`, stages six legal documents under
  `dist/legal/`, and publishes raw executables/assets to GitHub Releases. It
  does **not** create an MSI/NSIS installer. See [Releasing](RELEASING.md)
  for the current asset list and pre-tag checks.
- The updater expects both executables in each version directory; keep the
  sidecar next to the desktop binary in any manual package.
- Never modify the generated `src/catalog.rs` by hand. Regenerate it with
  `scripts/gen_catalog.py` and the JSON exports described in
  [scripts/README.md](../scripts/README.md) if the catalog data changes.

## Troubleshooting

| Symptom | Check |
|---|---|
| Build fails finding `rc.exe` or the Windows SDK | Install the Windows 10/11 SDK with the C++ build tools; ensure the SDK `bin` directory is on the environment used by `cargo`. |
| Build fails linking (`link.exe` not found) | Install the MSVC v143 C++ build tools and use a normal Windows terminal where Rust's MSVC toolchain can locate them. |
| Courier admin shows **Sin servicio** | Build `fleet-node.exe` (or set `LUMON_FLEET_NODE_URL` + `LUMON_FLEET_ADMIN_TOKEN`) and ensure a signed-in Courier admin can reach the node. |
| Managed activation fails with **No se encontró el componente Fleet Node** | Build the sidecar or set `LUMON_FLEET_NODE_BIN`; packaged builds need `fleet-node.exe` beside `lumon-desktop.exe`. |
| Automatic updates unavailable | Updates are Windows-only in the current codebase. On Windows, confirm the updater manifest signature and that URLs are HTTPS (or loopback HTTP for local tests). |
| Perf script prints a non-zero over-budget count | Do not claim completion; capture the reported count, rerun the script, and investigate before reporting done. |
| Release manifest says `UPDATE_SIGNING_KEY` is missing | Expected fail-closed behavior; configure the secret outside the repository. See [Releasing](RELEASING.md). |

## License and source terms

This is a source-available repository under the MIT License (`LICENSE`) with
the additional usage restriction in `NOTICE.md`. Contributions must be
compatible with that notice. See [docs/README.md](README.md) for privacy and
security links.
