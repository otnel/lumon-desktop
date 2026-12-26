# Contributing to Lumon Desktop

Lumon Desktop is a source-available Rust desktop application for the LUMON
marketplace. It is **not OSI-approved open source**: use is governed by the MIT
License in [`LICENSE`](LICENSE) together with the usage restriction in
[`NOTICE.md`](NOTICE.md), which prohibits use by Anthropic and Claude. By
contributing, you agree that your contribution is provided under those terms.
Do not remove, narrow, or work around `LICENSE` or `NOTICE.md`, and do not add
dependencies or assets that conflict with them.

## Before you start

1. Read [`README.md`](README.md), [`AGENTS.md`](AGENTS.md), and
   [`DESIGN.md`](DESIGN.md).
2. Load the mandatory project skills before changing code or UI:
   - `.claude/skills/lumon-desktop-design/SKILL.md`
   - `.claude/skills/lumon-desktop-engineering/SKILL.md`
   (mirrored under `.agents/skills/`).
3. For substantial changes, open a GitHub Issue first so the approach can be
   discussed before you invest implementation time.
4. Report security vulnerabilities privately as described in
   [`SECURITY.md`](SECURITY.md). Never open a public issue for a vulnerability.
   Conduct concerns go through [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

## Development setup

Lumon Desktop is **Windows-first**. The supported build target is Windows x64
with the MSVC toolchain; the Windows SDK `rc.exe` is required for the embedded
application icon. Automatic updates are Windows-only.

Required or useful tools:

- Rust `1.99.1` (pinned in `rust-toolchain.toml`, with `rustfmt` and `clippy`)
- Visual Studio C++ build tools (MSVC linker and Windows SDK `rc.exe`)
- Node 24 for `scripts/release_manifest.mjs`
- Optional: Rune CLI pinned to the revision documented in `README.md`

The repository contains two Cargo workspaces:

- **Root** (`lumon-desktop`): the desktop application. Rune is pinned to an
  immutable revision in `Cargo.toml`; do not update it casually.
- **`fleet/`**: the optional self-hosted Fleet Node workspace (`fleet-protocol`,
  `fleet-node`, `fleet-transport`, `fleet-cli`). It is independent of the root
  crate; building or testing it does not modify the desktop app.

## Code style and project rules

Follow the existing code and design conventions rather than introducing new
frameworks or patterns.

### Rust and structure

- Use `rustfmt` and resolve `clippy` findings in code you touch.
- No `unsafe`.
- No new UI framework and no icon library. Use Rune primitives and the inline
  Lucide-geometry icons already in the project.
- Use the shared UI primitives and design tokens; do not add one-off component
  factories where a shared primitive exists.
- Keep element keys stable. Tests, snapshots, and automation rely on them.
- Do not hand-edit generated files such as `src/catalog.rs`.
- Keep tests deterministic and offline by default. Live network probes must be
  ignored by default; generate ephemeral keys and tokens at runtime in Fleet
  tests, and never commit production keys or secrets.

### UI and behavior

- Follow `DESIGN.md` and the design/engineering skills for themes, layout,
  typography, motion, and component geometry.
- Preserve honest states: loading, empty, error, stale, and disabled states
  must remain explicit. Do not invent metrics, couriers, prices, reviews, or
  activity.
- Keep the OpenStreetMap attribution visible wherever a map is rendered.
- Preserve the three separate profiles (`Cliente`, `Courier admin`, `Negocio`)
  and their navigation boundaries.
- Keep accessibility and keyboard behavior intact, including Escape, outside
  click, and close-button dismissal rules for modals.

### Security invariants

- Never weaken or bypass update verification: Ed25519 manifest signature
  verification, SHA-256 and exact size checks, version comparison, staging
  integrity, and startup rollback must stay intact.
- Never add a plain-HTTP production update source. Development overrides for
  update testing are not production configuration.
- Never persist secrets, downloaded staging paths, or clear-text Fleet invite
  tokens/QR data. Invite secrets, session secrets, and env-supplied remote
  tokens stay in memory as documented in the code.
- Never put an admin or session token in a URL. Use the `Authorization` header
  as the clients do.
- Never log tokens, credentials, invite secrets, QR payloads, or personal data.
- Do not add telemetry or analytics without explicit maintainer review and a
  matching privacy update.

### No secrets and repository hygiene

Do not commit any of the following to code, comments, documentation, tests,
screenshots, or commits:

- Tokens, passwords, API keys, signing private keys, or OAuth client secrets
- Personal data, real account data, customer records, or private fleet data
- Internal hostnames, internal database or table names, or references to
  private systems and infrastructure
- `.env` files or local configuration copied from a real environment

The update signing private key belongs only in the repository's GitHub Actions
secret. Only the public verification key belongs in the source. Fleet and auth
tests must use ephemeral test values.

Before every commit, review both tracked modifications and untracked files for
accidental secrets, personal paths, and private references.

## Contribution licensing and DCO

Contributions are accepted under the MIT License in `LICENSE`, subject to the
usage restriction in `NOTICE.md`. No separate Contributor License Agreement
(CLA) is currently required.

Each commit must carry a Developer Certificate of Origin 1.1 sign-off:

```text
Signed-off-by: Your Name <YOUR_EMAIL>
```

Use `git commit -s` to add it and replace the placeholder with your own name
and email address. By signing off, you certify the
[Developer Certificate of Origin 1.1](https://developercertificate.org) and
confirm that you are entitled to submit the work under the project's terms.
Only use an identity and email address that you are authorized to use. If you
contribute on behalf of an organization, make sure you have permission to do
so.

No separate Contributor License Agreement is required for organizational
contributions.

## Verification before opening a pull request

Run the checks relevant to your change and include the results in your pull
request. The standard checks are:

```sh
# Root desktop crate (tests are the CI gate)
cargo test

# Formatting/lint review while the existing backlog is cleaned up
cargo fmt --check
cargo clippy --all-targets

# Headless snapshots (debug tooling)
cargo run -- --snap target/home.png --theme dark
cargo run -- --snap target/home-light.png --theme light
cargo run -- --snap target/color-dark.png --theme dark --scene color-dark
cargo run -- --snap target/product.png --scene product

# Frame-budget check: the run must report "over budget 0"
cargo run -- --script scripts/perf-scroll.json

# Fleet workspace (tests are the CI gate)
cargo test --manifest-path fleet/Cargo.toml --workspace
cargo fmt --check --manifest-path fleet/Cargo.toml
cargo clippy --manifest-path fleet/Cargo.toml --workspace --all-targets
```

CI currently gates the desktop, Fleet, and documentation checks on tests and
release-gate scripts; formatting and clippy findings are advisory until the
existing backlog is cleared. Do not introduce new warnings in touched code.

Release builds do not expose the debug snapshot/script tooling; use the default
dev profile for those checks. See [`scripts/README.md`](scripts/README.md) for
the perf script.

Additional expectations:

- **UI changes**: run the snapshots that cover the affected scenes and include
  before/after images in the pull request when practical. The perf script must
  report `over budget 0`; do not round a non-zero result down or claim success
  when a check could not be run. Report any check you could not run.
- **Updater changes**: keep the manifest signature/SHA-256 tests, version
  comparison tests, staging/commit tamper test, and launcher rollback test
  green. Release workflows must continue to fail closed when the signing
  secret is missing.
- **Fleet changes**: keep cross-tenant, JWS/DPoP, invite, retention, and live
  WebSocket tests green, and do not weaken transport or authentication checks.
- **Documentation changes**: check links, commands, file paths, and claims
  against the code. Do not include secrets, private systems, or invented
  contact details.

## Pull request process

- Work on a focused branch and keep the change scoped. Separate refactors from
  behavior changes where possible.
- Describe the problem, the approach, and the user-visible effect. Link related
  issues.
- Include verification results and screenshots/snapshots for UI work.
- Do not mix unrelated formatting, generated-file churn, or dependency updates
  into a focused change.
- Maintainers may request changes or decline a contribution for correctness,
  design, security, licensing, or maintenance reasons. Review and response are
  best effort; there is no guaranteed timeline.

For release work, maintainers bump `Cargo.toml`, push a matching `v*` tag, and
let the release workflow build and sign the release artifacts. Never commit the
signing private key, and rotate the update key only together with a new app
release that embeds the new public key.

## Questions and support

- Usage and bug reports: see [`SUPPORT.md`](SUPPORT.md).
- Security reports: [`SECURITY.md`](SECURITY.md).
- Conduct reports: [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

Use the repository issue and pull request templates when opening an issue or
pull request.
