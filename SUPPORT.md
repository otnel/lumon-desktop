# Support

Support for Lumon Desktop is provided on a **best-effort** basis by maintainers
and community contributors. There is no service-level agreement, guaranteed
response time, guaranteed fix, or guaranteed support for modified builds. To
help route your request correctly, use the channel that matches it.

## Where to get help

| Topic | Channel |
|---|---|
| Reproducible bugs, build problems, documentation errors, feature requests | [GitHub Issues](https://github.com/otnel/lumon-desktop/issues) |
| Security vulnerabilities | Private GitHub Security Advisories; see [`SECURITY.md`](SECURITY.md). Never open a public issue. |
| Code of Conduct concerns | Private contact with a maintainer through GitHub; see [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) |
| Accounts, email verification, orders, payments, marketplace data, or a hosted Backend | The operator of the Backend or distributor of your build. See "Accounts and Backend services" below. |
| A Fleet Node deployment or courier data | The operator who deployed or administers that Fleet Node. See "Fleet Node" below. |
| Questions about contributing | Read [`CONTRIBUTING.md`](CONTRIBUTING.md), then use GitHub Issues. |

Use GitHub Issues for public questions; do not use public issues for security
or conduct reports.

Before opening an issue, search existing issues for the same symptom. Use one
issue per distinct problem and keep the discussion focused.

## What to include in a bug report

Please include:

- The app version (from the release tag or `Cargo.toml`) and commit if you
  built from source
- Windows version and architecture; whether you used a release asset or built
  locally
- The affected profile (`Cliente`, `Courier admin`, or `Negocio`) and screen or
  scene
- Clear steps to reproduce, expected behavior, and actual behavior
- Whether a Fleet Node is configured (managed one-click node, self-hosted node,
  or no node), without including its token
- Relevant screenshots, snapshots, or minimal redacted log excerpts

For development and verification issues, also state which commands you ran
(`cargo test`, Clippy, snapshot scenes, `scripts/perf-scroll.json`, Fleet
workspace tests) and the results, including any check you could not run.

### Redact before you post

Never paste any of the following into a public issue, screenshot, or log:

- Passwords, verification codes, bearer tokens, admin tokens, or signing keys
- `fleet-node.json`, `cloud-token.txt`, `session.txt`, `accounts.txt`, or other
  files containing tokens or account data
- Fleet invite QR images, invite links, or invite codes
- Personal data such as cédulas, home addresses, customer details, courier
  locations, incident descriptions, or real order records
- Local SQLite database files, production backups, or full configuration dumps

If a screenshot contains a map, address, courier name, or invite QR code, crop
or redact it first. Share the smallest excerpt needed to reproduce the problem.

## Supported versions

Supported versions are limited to the **0.2.x** source line. No `v*` tag or
GitHub Release has been published yet, so current 0.2.x builds are source
builds; older snapshots, untagged commits, and modified or self-built builds
are unsupported unless the problem also reproduces in a supported build. The
desktop updater is Windows x64 only. See [`SECURITY.md`](SECURITY.md) for the
supported-versions policy.

The `fleet/` workspace is developed and tested independently of the desktop
crate. Its support follows the same best-effort model; include the Fleet Node
version or commit and whether you run a release binary or a local build.

## Accounts and Backend services

The repository makes the desktop application and optional Fleet Node source
available. It does **not** provide or operate every account, marketplace, or
Fleet reporting Backend that a build may be configured to use. A distributor or
operator can point the app at a configurable external Backend.

If you cannot sign in, did not receive a verification email, need account
recovery, have a question about an order, payment, review, merchant profile,
saved address, or want to request access to or deletion of data held by a
Backend, contact the **Backend operator or distributor** for that deployment.
Repository maintainers generally cannot reset your password, verify your
account, issue refunds, read order data, or delete server-side records.

Before distributing a build, the distributor or Backend operator must publish
its legal name, privacy contact, and support contact in its own notice and in
its deployment copies of [`PRIVACY.md`](PRIVACY.md) and [`TERMS.md`](TERMS.md).

## Fleet Node

A Fleet Node is self-hosted or run as a managed local sidecar on the Courier
admin's machine. The agency administrator who activates or configures the node
is responsible for its operation, access tokens, database protection, retention
settings, and responding to courier data requests.

Repository maintainers do not have access to your Fleet Node, its database, its
local logs, or any Backend it reports to. For loss of admin access, courier
roster problems, location data questions, incident records, or deletion
requests, contact the operator of that deployment. For suspected code
vulnerabilities in the Fleet Node, report privately through
[`SECURITY.md`](SECURITY.md).

## What is out of scope

Repository support does not include:

- Account, billing, refund, delivery, or marketplace dispute resolution
- Custom development, migration, or deployment consulting
- Emergency, safety, or dispatch services. Do not rely on maps, GPS, or Fleet
  views for emergency response; see [`TERMS.md`](TERMS.md).
- Legal, privacy, or compliance advice
- Requests to bypass authentication, update verification, invite controls, or
  retention settings

For security reports, use the private process in [`SECURITY.md`](SECURITY.md).
For conduct reports, use [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
