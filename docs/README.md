# LUMON Desktop documentation

LUMON Desktop is a native **Windows** desktop client for the LUMON neighborhood
marketplace, written in Rust with the Rune UI framework (GPU-rendered UI, no
webview and no JavaScript runtime). This repository is **source-available**:
the code is licensed under MIT (`LICENSE`) with the additional usage
restriction in `NOTICE.md`. Use the source-available terms in those two files
as the authoritative license statement.

These pages are the working technical documentation for the desktop app, its
Fleet Node sidecar, and its release process. The product and contributor
overview lives in the repository root.

## Documents

| Document | What it covers |
|---|---|
| [Architecture](ARCHITECTURE.md) | Components, trust boundaries, auth and Fleet flows, data ownership, maps, updater, and local files. |
| [Building](BUILDING.md) | Windows prerequisites, toolchain pins, desktop and Fleet Node builds, tests, snapshots, and development overrides. |
| [Self-hosting](SELF_HOSTING.md) | Fleet Node deployment, issuer/JWKS, Core registration and ingestion, OpenTunnel/direct TLS, retention, tests, and shared `fleet-protocol`. |
| [Releasing](RELEASING.md) | Version/tag rules, the signing key, manifest build, release assets, rollback, action pinning, and the pre-tag checklist. |
| [Licensing](LICENSING.md) | Source-available position, license document map, Cargo metadata alignment, assets, and the release notice checklist. |
| [Brand and assets](BRAND_AND_ASSETS.md) | Brand/trademark caveats, excluded unverified assets, and asset-clearance requirements before public release. |

## Project references

- [README.md](../README.md) — product overview, features, and commands.
- [AGENTS.md](../AGENTS.md) — non-negotiable product, design, and engineering rules.
- [DESIGN.md](../DESIGN.md) — canonical visual direction and interaction rules.
- [CHANGELOG.md](../CHANGELOG.md) — notable changes and current behavior notes.
- [Fleet Node README](../fleet/README.md) — Fleet v1 HTTP/WebSocket protocol, configuration, and operator CLI.
- [scripts/README.md](../scripts/README.md) — perf script, catalog generation, and manifest signing.
- [CONTRIBUTING.md](../CONTRIBUTING.md), [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md), and [SUPPORT.md](../SUPPORT.md) — contribution, conduct, and support guidance.
- [ASSETS.md](../ASSETS.md) — asset inventory, exclusion status, and provenance requirements.

## Current baseline

- **Supported platform:** Windows x64 with the MSVC toolchain, Visual Studio C++
  build tools, and the Windows SDK (`rc.exe` for the embedded app icon).
  Linux and macOS builds are not supported or released.
- **Toolchain:** Rust `1.99.1` (pinned by `rust-toolchain.toml`) in one root
  Cargo workspace with a single `Cargo.lock`; edition 2024 for the desktop
  crate and edition 2021 for the Fleet crates. Rune is a pinned git dependency
  at commit `705c95710c6ed650dcb5888081542f3efbd27a1e`.
- **Backend boundary:** interactive launches use the configurable LUMON /
  LUMON API (`https://api.pymeshub.lat` by default, overridden by
  `LUMON_API_URL`). The desktop can run a bundled managed local Fleet Node
  sidecar; a remote node can be supplied with environment overrides. The
  optional LUMON Core issuer/JWKS and report-ingestion side of Fleet is a
  boundary with the LUMON backend, not code in this repository.
- **Updates:** signed GitHub Releases only. `manifest.json` + `manifest.sig`
  are verified with an embedded Ed25519 public key before artifacts are
  downloaded into staging under `%LOCALAPPDATA%\Lumon` and checked by SHA-256
  and exact size.
- **Release state:** official GitHub Releases are published (`v0.2.0`,
  `v0.2.1`, `v0.2.2`, `v0.3.0`, `v0.3.1`, `v0.3.2`, `v0.3.3`, `v0.4.0`, `v0.5.0`); the current `Cargo.toml` version is `0.5.1`. See
  [Releasing](RELEASING.md) for the release checklist.

## Privacy and security links

- **Repository privacy notice:** [PRIVACY.md](../PRIVACY.md) — operator-neutral
  notice covering local files, Backend data, maps, Fleet operations, and
  retention. A distributor or Backend operator must publish its own deployment
  notice before offering the app.
- **Repository security policy:** [SECURITY.md](../SECURITY.md) — supported
  versions, private vulnerability reporting through GitHub Security Advisories
  (<https://github.com/otnel/lumon-desktop/security/advisories/new>), safe
  harbor, and security boundaries. Never open a public issue for a
  vulnerability.
- **Terms and legal documents:** [TERMS.md](../TERMS.md),
  [LICENSE](../LICENSE), [NOTICE.md](../NOTICE.md),
  [ACKNOWLEDGEMENTS.md](../ACKNOWLEDGEMENTS.md),
  [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md), and
  [LICENSING](LICENSING.md). The release workflow stages `LICENSE`,
  `NOTICE.md`, `ACKNOWLEDGEMENTS.md`, `THIRD_PARTY_NOTICES.md`, `PRIVACY.md`,
  and `SECURITY.md` as release assets; `TERMS.md`, `LICENSING.md`, and
  `BRAND_AND_ASSETS.md` are repository documents. See
  [Releasing](RELEASING.md).
- **LUMON public pages:** [Privacy Policy](https://lumon.sh/legal/privacy-policy),
  [Legal](https://lumon.sh/legal), and
  [Data requests](https://lumon.sh/data-request).
- **Account security (passkeys):** in LUMON Desktop, **Ajustes → Seguridad →
  Passkeys y seguridad** opens the default web origin at
  `/sign-in?to=/marketplace/settings/security` (sign-in required; the origin is
  `https://lumon.sh` unless `LUMON_WEB_URL` overrides it).

> Documentation scope: public docs live under `docs/`; `docs/internal/` and
> `docs/private/` are excluded by `.gitignore`. The release legal files live at
> the repository root. The notices are operator-neutral; each distributor or
> Backend operator must publish its own deployment identity, contacts, and
> notice before offering the app.
