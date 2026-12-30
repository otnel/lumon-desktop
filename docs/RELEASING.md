# Releasing and updates

LUMON Desktop ships through signed GitHub Releases. The release workflow is
`.github/workflows/release.yml`, triggered by pushing a `v*` tag. The app
checks the latest release's signed manifest, verifies the embedded Ed25519
public key, checks each artifact's SHA-256 and exact size, downloads into
staging under `%LOCALAPPDATA%\Lumon`, and installs into versioned directories
with startup rollback.

**Current state:** official `v0.2.0`, `v0.2.1`, `v0.2.2`, `v0.3.0`, `v0.3.1`, `v0.3.2`, `v0.3.3`, `v0.4.0` and `v0.5.0` releases
are published on GitHub Releases, and the root `Cargo.toml` is `0.5.1`. The
release workflow
stages the desktop, Fleet Node, native shell and versioned runtime executables,
signs `manifest.json`/`manifest.sig` (schema 1) and
`manifest-v2.json`/`manifest-v2.sig` (schema 2), verifies both signatures and
artifact hashes, and publishes them with `--verify-tag` plus six legal
documents under `dist/legal/`.

## Release assets and legal attachments

The workflow's `Publish GitHub Release` step currently attaches:

Update assets:

- `lumon-desktop.exe`
- `Lumon-Setup-x64.exe` (personal install with the signed updater)
- `Lumon-x64.msi` (machine-wide managed install; self-updater disabled)
- `lumon-runtime.exe` (versioned windowless Rune runtime for the native shell)
- `lumon-shell.exe` (persistent native shell)
- `fleet-node.exe`
- `manifest.json`
- `manifest.sig`
- `manifest-v2.json` (schema 2 with runtime/shell entries)
- `manifest-v2.sig`

The Windows CI job builds `Lumon-Setup-x64.exe` with pinned Inno Setup 6.4.3
from `resources/windows/setup.iss` and `Lumon-x64.msi` with pinned WiX 5.0.2
from `resources/windows/managed.wxs` via `scripts/build_installers.ps1` after
staging the verified release executables. It then runs
`scripts/verify_installers.ps1` on a real Windows runner to exercise install,
upgrade from the published `0.3.0` release, repair, cross-edition guards,
uninstall and `pymeshub://` deep-link registration for both the personal setup
and the managed MSI before uploading the release artifact. The managed MSI is marked by
`%ProgramFiles%\Lumon\managed.install`; `lumon-desktop.exe` detects that marker
and disables its self-updater, updates card and protocol registration. The
personal setup installs the stable root launcher, `lumon-shell.exe`, the
initial versioned runtime (`runtimes\versions\<version>\lumon-runtime.exe` +
`fleet-node.exe`), `runtimes\runtime-state.json` and the `pymeshub` protocol
handler under HKCU. Older `versions/` installations migrate once through the
0.3.2 bridge to the shell layout. Both installers stamp the Start Menu/Desktop
shortcuts with the AppUserModelID `lat.pymeshub.desktop`, which the desktop and
`lumon-shell` register on every launch (`src/shell_identity.rs`); Windows
therefore pins the stable root launcher instead of a `versions/<version>/`
executable, so taskbar pins survive self-updates.

Legal attachments (staged from `dist/legal/`):

- `LICENSE`
- `NOTICE.md`
- `ACKNOWLEDGEMENTS.md`
- `THIRD_PARTY_NOTICES.md`
- `PRIVACY.md`
- `SECURITY.md`

Before staging, the workflow checks that each legal document exists and is
non-empty and fails closed otherwise. The six files currently exist at the
repository root. `TERMS.md`, `ASSETS.md`, `LICENSING.md` (under `docs/`), and
`docs/BRAND_AND_ASSETS.md` are repository documents but are not currently
staged as release assets; decide deliberately whether to attach or reference
them before the first release.

Do not upload signing keys, private config, downloaded staging files, or
uncleared assets as release assets.

Current workflow invocation (from `.github/workflows/release.yml`):

```sh
gh release create "$GITHUB_REF_NAME" \
  dist/lumon-desktop.exe \
  dist/Lumon-Setup-x64.exe \
  dist/Lumon-x64.msi \
  dist/lumon-runtime.exe \
  dist/lumon-shell.exe \
  dist/fleet-node.exe \
  dist/update/manifest.json \
  dist/update/manifest.sig \
  dist/update/manifest-v2.json \
  dist/update/manifest-v2.sig \
  dist/legal/LICENSE \
  dist/legal/NOTICE.md \
  dist/legal/ACKNOWLEDGEMENTS.md \
  dist/legal/THIRD_PARTY_NOTICES.md \
  dist/legal/PRIVACY.md \
  dist/legal/SECURITY.md \
  --verify-tag \
  --title "LUMON Desktop $GITHUB_REF_NAME" \
  --generate-notes
```

The release workflow refuses to publish if `PRIVACY.md`, `SECURITY.md`, or
`TERMS.md` contain placeholder markers, or if [`ASSETS.md`](../ASSETS.md) still
lists any **Excluded** asset. Review the supported-versions table in
`SECURITY.md` (it currently lists `0.5.x`) against the version you are about to
tag, and complete the asset-clearance and third-party review described in
[LICENSING.md](LICENSING.md), [BRAND_AND_ASSETS.md](BRAND_AND_ASSETS.md), and
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

## Version and tag rules

1. **`Cargo.toml` is the single version source.** After writing the new
   `## [X.Y.Z] - YYYY-MM-DD` changelog section, run
   `node scripts/bump_version.mjs minor` (or `patch`/`major`/`--version X.Y.Z`):
   it updates `version` in the root `[package]` and `[workspace.package]` (both
   currently `0.5.1`), refreshes the workspace package entries in `Cargo.lock`,
   updates the
   current-version strings in docs/skills and keeps both skill mirrors
   byte-identical. Run `node scripts/bump_version.mjs --check` to validate the
   result; it never rewrites historical releases. The Fleet crates inherit the
   workspace version.
2. **The tag must match the crate version exactly**, without the leading `v`.
   For `Cargo.toml` version `X.Y.Z`, push tag `vX.Y.Z`. The workflow's
   **Verify tag matches Cargo version** step checks both `[package].version`
   and `[workspace.package].version` in `Cargo.toml` and fails closed if either
   is missing or differs from the tag suffix.
3. Use semantic versions (`X.Y.Z`; the manifest validator also parses
   prerelease/build suffixes, but the release manifest is signed on the
   `stable` channel and the updater only offers strictly newer semantic
   versions). Prefer a normal `vX.Y.Z` release for the current workflow.
4. The release manifest uses the tag-derived version for the release and
   includes the `fleet-node.exe` artifact.
5. Both Rust builds in the workflow use `--locked`: it builds the Fleet Node
   sidecar first, then builds the desktop with `--features bundled-sidecar`
   and `LUMON_FLEET_NODE_BIN=target/release/fleet-node.exe` so the published
   `lumon-desktop.exe` is one self-contained executable that embeds a verified
   copy of the sidecar. The sidecar binary is still attached for the signed
   updater manifest and existing installs. Commit the root `Cargo.lock` so both
   locked builds match the source. Run the same locked builds locally if you
   reproduce the release.
6. Tags are pushed only after the checklist below. Pushing a tag starts the
   build/sign/verify/publish workflow; there is no separate manual dispatch in
   the current workflow.

```sh
git tag vX.Y.Z
git push origin vX.Y.Z
```

## Signing key management

The updater trusts one embedded Ed25519 public key:

- `UPDATE_PUBLIC_KEY_HEX` lives in `src/updater/verify.rs` and is compiled
  into the app. The public key is not a secret.
- The matching private key is a GitHub Actions secret named
  `UPDATE_SIGNING_KEY`, encoded as base64 PKCS8 Ed25519 DER. It must exist
  only in GitHub Actions secrets, never in this repository, release assets,
  build logs, issues, chat, or shell history.

Generate a keypair (maintainers only):

```sh
node scripts/release_manifest.mjs keygen
```

The script prints `UPDATE_PUBLIC_KEY_HEX` and `PRIVATE_KEY_BASE64`. Store the private
value only as the `UPDATE_SIGNING_KEY` secret and put the public hex in
`src/updater/verify.rs` only when provisioning or rotating the key. Clear
local terminal history/scrollback as appropriate; do not commit the output.

Both the manifest script and the workflow fail closed when
`UPDATE_SIGNING_KEY` is missing or invalid. Keep that behavior: never make the
workflow fall back to an unsigned manifest or skip signature checks. The
workflow's **Verify manifest signature and artifact integrity** step reads
`UPDATE_PUBLIC_KEY_HEX` from `src/updater/verify.rs` and checks the generated
manifest/signature/binaries against that embedded key before publishing.

### Rotation

Old clients trust only the public key embedded in their own binary. A release
signed with a brand-new key cannot update a client that only knows the old
key. To rotate without breaking updates:

1. Publish a normal release **signed with the old key** whose app binary
   embeds the new public key.
2. After that release is widely installed, switch the `UPDATE_SIGNING_KEY`
   secret to the new private key and sign subsequent releases with it.
3. Never replace the secret first, and never remove the old key from a
   client before that client has received a release embedding the new key.

Because the current updater verifies a single embedded key and the workflow
uses one secret, coordinated rotation is a maintainer release operation.

## Build, manifest, and verification

The Windows release artifact is built once by the `main` CI desktop job and
uploaded as a one-day `windows-release-assets` artifact (a single
`cargo test --release --locked` compile, `cargo build --release --locked -p
fleet-node`, and `cargo build --release --locked --features bundled-sidecar`
with the release Cargo cache). That job uses `contents: read` and has no
signing secret.

The tag workflow has one fast Ubuntu `publish` job with `actions: read` and
`contents: write`, and the only job that receives `UPDATE_SIGNING_KEY`. It
checks the tag/Cargo versions and legal/asset gates, resolves the exact-commit
successful `main` CI run through the Actions API, and downloads its
`windows-release-assets` artifact (GitHub CLI uses the token from
`actions: read`). It then:

1. Runs `scripts/release_manifest.mjs build` with the tag version, the `v*`
   tag, both binaries, the GitHub release download base URL, and `dist/update`,
   with `UPDATE_SIGNING_KEY` supplied from the repository secret.
2. Verifies the generated manifest signature, version, artifact URLs, SHA-256
   hashes, and sizes in a Node step against the embedded public key and the
   built binaries.
3. Publishes a GitHub Release with `gh release create --verify-tag`, the update
   assets, and the staged legal documents.

Release fails closed when there is no successful `main` CI run for the tagged
commit or its one-day artifact has expired; push/merge the exact commit to
`main`, let CI finish, and tag again. This guarantees the published binaries
came from a tested commit and keeps the signing secret off the Windows runner.

Local equivalent (only with your own signing secret; do not paste a real key
into shared history; replace `X.Y.Z` with the actual version and tag):

```sh
UPDATE_SIGNING_KEY=<base64-key> node scripts/release_manifest.mjs build \
  --version X.Y.Z --tag vX.Y.Z \
  --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe \
  --base-url https://github.com/otnel/lumon-desktop/releases/download/vX.Y.Z \
  --out dist/update
```

The script:

- validates the version pattern and that the tag starts with `v` followed by
  a digit;
- verifies both artifacts exist and are files;
- hashes each artifact with SHA-256 and records its exact byte size;
- writes `manifest.json` with `schema: 1`, `version`, `channel: "stable"`,
  `publishedAt`, `notesUrl`, and
  `files["windows-x64"].desktop` / `.fleetNode` (`url`, `sha256`, `size`);
- signs the **exact manifest bytes** with Ed25519 and writes the hex signature
  to `manifest.sig` (with a trailing newline).

The workflow verification step additionally confirms that `manifest.sig` is a
128-character hex Ed25519 signature over the exact manifest bytes, that the
manifest version matches the tag, that artifact URLs point at the release's
`releases/download/<tag>/` base, and that every manifest SHA-256 and size
matches the staged binary.

The app's verification behavior (`src/updater/`):

- Fetches `manifest.json` and the matching `manifest.sig` (default:
  `https://github.com/otnel/lumon-desktop/releases/latest/download/manifest.json`);
  dev overrides are `LUMON_UPDATE_MANIFEST_URL` and
  `LUMON_UPDATE_SIGNATURE_URL`.
- Verifies the manifest signature with the embedded public key (`ring`).
- Validates schema `1`, channel `stable`, semver, `windows-x64` desktop and
  Fleet Node artifacts, HTTPS URLs (loopback HTTP only for local tests),
  64-hex SHA-256 values, and non-zero bounded sizes (up to 512 MiB per
  artifact).
- Only offers a version strictly newer than the running app; no downgrades.
- Downloads with bounded buffers and hashes while streaming into
  `%LOCALAPPDATA%\Lumon\staging`; failed staging is discarded. It requires
  exact size plus matching SHA-256 before reporting an update ready and again
  before activation.

Never weaken these checks, add a plain-HTTP production manifest/artifact
source, or persist downloaded paths, progress, or errors. `auto_check` is the
only persisted updater preference.

## Workflow action pinning

The workflow currently pins all actions to full commit SHAs, with
human-readable version comments, and uses least-privilege permissions:

- `actions/checkout` — pinned full SHA with a `v7.0.1` comment, plus
  `persist-credentials: false`.
- `dtolnay/rust-toolchain` — pinned full SHA with a `1.99.1` comment.
- `actions/setup-node` — pinned full SHA with a `v7.2.0` comment.
- Top-level `permissions: {}` with job-scoped `contents: write`; a
  non-cancelling `concurrency` group keyed by `github.ref`.

**Recommendation:** keep this posture. Every third-party action in a release
pipeline that can access `UPDATE_SIGNING_KEY` or publish assets should remain
pinned to a full 40-character commit SHA with a version comment. Update pins
deliberately through a reviewed pull request, verify the new SHA against the
upstream release/tag, and never revert to mutable tags or branches (for
example `@master`). Keep job permissions limited to what the release needs.
Review the workflow whenever actions or toolchain versions change; see
`.github/workflows/release.yml` for the exact current SHAs.

## Rollback and recovery

The install layout under `%LOCALAPPDATA%\Lumon` (override
`LUMON_UPDATE_INSTALL_ROOT` / `LUMON_RUNTIME_INSTALL_ROOT` for development/tests)
is:

```text
lumon-desktop.exe      stable root launcher + AUMID shortcut target
lumon-shell.exe        persistent shell window (personal installs)
runtimes/runtime-state.json  committed runtime version for the shell
runtimes/versions/<v>/ lumon-runtime.exe + fleet-node.exe
shell-instance.lock    single-instance lock (held while shell runs)
shell-pending/         short-lived launch/deep-link mailbox
versions/<version>/    legacy desktop install layout (managed/fallback updates)
update-state.json      legacy current / previous / pending / attempts / confirmed
staging/               legacy downloads before activation
update.log             local launcher/helper diagnostics
```

Personal installs (0.3.2+ and the one-time bridge from older `versions/`
installs) run the persistent `lumon-shell.exe` window with versioned runtimes
from `runtimes/versions/`. Shell update acceptance stages the next runtime
(and Fleet Node) from signed `manifest-v2`, snapshots the current UI, prepares
the next generation alongside, runs the same 1.7 s lens and swaps the frame
source in the same window without closing it. Shell commits mark the runtime
current and remove older `runtimes/versions/` directories. The 0.3.1 to 0.3.2
bridge is the only update that closes and reopens the window once. Managed MSI
installs keep the desktop executable and update through Windows Installer.

**Automatic startup rollback (legacy desktop layout):** accepting an update
commits the version directory, records `pending` and `previous` in
`update-state.json`, and starts a detached `--update-helper` process that
relaunches after the old process exits. The new version records an attempt at
startup and clears `pending` after setup confirms. If it exits or crashes before
confirming, the next launch rolls back to `previous` and clears `pending`. The
root launcher also falls back to the previous version when the pending candidate
never confirmed. After a confirmed launch, older `versions/` directories,
`previous` and abandoned `staging/` downloads are deleted automatically.
Shell-hosted updates abort the swap before commit if the next runtime fails to
spawn, handshake, restore or deliver its first frame, keeping the active
runtime on screen; after commit, older runtime directories are deleted and the
shell restarts the active runtime if it exits unexpectedly. Tests in
`src/updater/` and `crates/lumon-shell/src/updater.rs` cover the launcher
rollback/preference path, staging/commit tamper handling, runtime cleanup and
signed manifest verification; keep them green.

**Releasing a fix:** treat published release assets as immutable. If a build
is bad, publish a new release with a higher semantic version rather than
replacing the bad asset under the same tag. Clients that failed before
confirming can roll back automatically; clients that confirmed the bad version
need the newer release to update forward. Do not rely on editing
`update-state.json` by hand on user machines as a release procedure.

**Data safety:** config (`%APPDATA%\lumon-desktop`), SQLite databases, and
sessions live outside `%LOCALAPPDATA%\Lumon` and are not modified by updates.
Preserve that separation; never add profile or database migration steps to the
update commit path without an explicit design and rollback plan.

## Pre-tag checklist

Before creating the first or any subsequent `v*` tag:

- [ ] The working tree is clean and reviewed; no secrets, tokens, private
      keys, personal paths, or private infrastructure references were added.
- [ ] `node scripts/bump_version.mjs --check` passes and both skill mirrors
      are byte-identical.
- [ ] The six legal release documents exist and are non-empty (`LICENSE`,
      `NOTICE.md`, `ACKNOWLEDGEMENTS.md`, `THIRD_PARTY_NOTICES.md`,
      `PRIVACY.md`, `SECURITY.md`); the workflow stages and attaches them.
      Confirm `PRIVACY.md`, `TERMS.md`, and `SECURITY.md` have no placeholder
      markers and review the supported-versions table in `SECURITY.md` against
      the version being tagged.
- [ ] Asset provenance, trademark, map-provider, and dependency notice review
      is complete per [ASSETS.md](../ASSETS.md),
      [LICENSING.md](LICENSING.md), and
      [BRAND_AND_ASSETS.md](BRAND_AND_ASSETS.md). Do not publish uncleared
      assets.
- [ ] The root `Cargo.toml` `[package]` and `[workspace.package]` versions
      match the intended tag (tag is `v` + crate version), the root
      `Cargo.lock` is committed if changed, and `CHANGELOG.md`/release notes
      are ready.
- [ ] `cargo test --release --locked --workspace` passes (including updater
      signature, SHA-256/size, staging tamper, and rollback tests). Confirm
      `cargo build --release --locked -p fleet-node` and the bundled desktop
      build succeed.
- [ ] UI checks are current: `cargo test` passes; any visual or performance
      check run is reported accurately (the legacy perf script needs a catalog
      fixture or live cached catalog).
- [ ] `UPDATE_SIGNING_KEY` exists as a GitHub Actions secret outside the
      repository and corresponds to the `UPDATE_PUBLIC_KEY_HEX` embedded in
      `src/updater/verify.rs`. Confirm key rotation has not been half-applied.
- [ ] Action SHA pins, `persist-credentials: false`, scoped permissions, and
      the `--locked` build steps in the workflow have been reviewed.
- [ ] Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.
- [ ] After the workflow finishes, verify the GitHub Release contains the
      desktop, installer, runtime, shell and Fleet Node executables,
      `manifest.json`, `manifest.sig`, `manifest-v2.json`, `manifest-v2.sig`,
      and the six legal attachments; check that the build and publish jobs used
      the expected version and that the installer verification step passed.
- [ ] Exercise the update path from the previous version (using a test install
      root or a local manifest/signature fixture with the dev overrides) and
      confirm the new version launches, confirms setup, and that a simulated
      pre-confirm crash rolls back on the next launch.

## Current release state

- Official `v0.2.0`, `v0.2.1`, `v0.2.2`, `v0.3.0`, `v0.3.1`, `v0.3.2`, `v0.3.3`, `v0.4.0` and `v0.5.0` releases are
  published on GitHub Releases; the current root version is `0.5.1`.
- Only Windows x64 is produced and accepted by the updater.
- The workflow reuses the verified same-commit main CI artifact and keeps
  signing/publishing in a separate least-privilege Ubuntu job; it publishes the
  desktop, installers, runtime, shell, Fleet Node, schema-1 and schema-2 signed
  manifests, and six legal documents, pins all actions to full commit SHAs,
  verifies both manifest signatures and artifact hashes before publishing, and
  fails closed when `UPDATE_SIGNING_KEY` is missing.
- Main CI runs both test suites, builds the shell/runtime artifacts, runs the
  real Windows installer functional verification and checks the legal/asset
  gates before uploading the artifact; the tag workflow verifies the
  tag/Cargo versions, legal/asset gates, manifest signatures and artifact
  hashes before publishing.

See [docs/README.md](README.md) for the documentation index and privacy and
security links. This repository is source-available under MIT (`LICENSE`) with
the usage restriction in `NOTICE.md`; those two files are the authoritative
license statement.
