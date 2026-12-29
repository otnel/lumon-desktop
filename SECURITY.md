# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| 0.5.x | Yes |
| Earlier versions, untagged commits, and modified or self-built builds | Best effort only; not guaranteed |

Security fixes target the **0.5.x** line. Official Windows x64 releases are
published on GitHub Releases; the latest released version defines the current
supported build. Older snapshots are not supported, and this table is not a
commitment to backport every change.

## Reporting a vulnerability

**Do not open a public issue, pull request, discussion, or social post with
exploit details.** Report privately through GitHub Security Advisories:

<https://github.com/otnel/lumon-desktop/security/advisories/new>

Include enough detail to reproduce and assess the issue:

- Affected version, release tag, or commit, and whether the build is official
  or self-built
- Windows version and architecture
- Affected area (desktop app, updater, Fleet Node, Fleet transport, invite flow,
  authentication handoff, or local storage)
- Impact and the threat model or attacker capability required
- Minimal reproduction steps or proof of concept
- Relevant logs or configuration **redacted** to remove tokens, credentials,
  personal data, invite QR codes, and private endpoints
- Whether you intend to publish, and any disclosure deadline you are proposing

Never send production secrets, signing private keys, admin tokens, live invite
codes/QR payloads, real courier locations, or third-party personal data. If a
proof of concept requires live data, use a local test instance and ephemeral
keys.

GitHub private vulnerability reporting for this repository is the intake
channel; do not send reports to personal email or social channels.

### What to expect

Reports are handled on a best-effort basis. There is no response-time SLA and
this project does not currently offer a bug bounty. Maintainers will try to
acknowledge and triage the report, ask for clarification when needed, and
coordinate a fix and release. Please give maintainers a reasonable opportunity
to investigate and ship a fix before public disclosure. Credit can be offered in
the advisory or release notes if you wish.

No fixed disclosure timeline is promised. Maintainers coordinate disclosure
with the reporter once a fix or mitigation is available.

## Safe harbor

The project maintainers welcome good-faith security research on the source code
and official artifacts in this repository, and will not initiate legal action
or ask GitHub to suspend an account for research that stays within this policy.

Safe harbor conditions:

- Only test installations, devices, and accounts you own or have explicit
  permission to test.
- Do not access, modify, retain, or disclose other people's data. If you
  encounter personal data or access beyond the intended test scope, stop, do
  not use or distribute it, and report what happened.
- Do not disrupt services, run denial-of-service or resource-exhaustion tests,
  spam, conduct social engineering, perform physical attacks, or test the
  supply chain or real users.
- Do not exploit a finding beyond the minimum needed to demonstrate it.
- Do not test third-party Backend deployments, Fleet Node deployments, map or
  geocoding providers, GitHub, OAuth providers, or tunnel relays without their
  operator's permission. This policy only covers the repository's own code and
  official artifacts.

This safe harbor does not waive or limit any third party's rights, and the
project may revise this policy. It is not a promise that no third party will
respond to your research.

## Security controls and boundaries

### Signed updates and rollback

The Windows x64 updater is designed to fail closed:

- Production update checks fetch the release manifest and its signature over
  HTTPS from the repository's GitHub Releases location. Development overrides
  for alternate manifest URLs, signature URLs, or install roots exist for local
  testing and are not production configuration.
- The manifest signature is an Ed25519 signature over the exact manifest bytes,
  verified against a public key embedded in the app. A manifest from an
  untrusted source cannot authorize an update without that key.
- Artifact URLs in the manifest must use HTTPS, except loopback HTTP addresses
  accepted for local development. Embedded URL credentials are rejected.
- The manifest schema, channel, semantic version, artifact URL, SHA-256 format,
  and size bounds are validated. An update is accepted only when its version is
  strictly newer than the running version.
- Each downloaded artifact is streamed with a size cap, then checked for exact
  size and SHA-256 before it is staged. Staging tampering or a failed check
  aborts the update.
- Verified artifacts are staged under the versioned install root and activated
  through an atomic state file. A version that exits or crashes before
  confirming setup is rolled back to the previous version on the next launch.
- User configuration, SQLite databases, and sessions live outside the versioned
  install directories and are left untouched by an update. Update diagnostics
  in the local update log are local only; secrets and downloaded staging paths
  are not persisted there.
- The release workflow checks that the pushed `v*` tag matches `Cargo.toml`,
  builds the desktop app and Fleet Node sidecar, and signs the manifest. It
  fails closed when the signing secret is missing. The private signing key lives
  only in a GitHub Actions secret; only the public key belongs in the source.
  Rotating the key requires shipping a new app release that embeds the new
  public key.

Contributors and researchers must not weaken these checks or add a plain-HTTP
production update source. An attacker who can set local environment variables
or replace the local install directory already has user-level control; keep the
dev overrides out of distributed configurations. Release builds additionally
ignore every development override (`LUMON_API_URL`, `LUMON_WEB_URL`,
`LUMON_FLEET_*`, `LUMON_UPDATE_*`): `src/dev_env.rs` only reads them in debug
builds, so inherited environment variables cannot redirect a distributed binary
to another API, web origin, Fleet node or install root.

### Fleet admin authentication and node exposure

- Fleet admin REST endpoints and the live WebSocket authenticate with a single
  admin bearer token sent in the `Authorization` header. Token comparison is
  constant time. Courier tokens never authorize admin routes.
- The admin WebSocket rejects tokens in URL query parameters, checks the
  `Origin` header against the request host or an explicit allowlist, limits
  concurrent connections, uses bounded broadcast buffers, and disconnects
  lagging clients so they must resync. The token is never accepted in a URL.
- The one-click managed node generates a random admin token, agency/node IDs, a
  loopback port, and a SQLite path. The admin token and optional report-ingest
  token are stored in `fleet-node.json` under the user configuration directory,
  which is protected with user-profile permissions (0600 on Unix). Tokens
  supplied through the environment for a remote node remain in memory.
- Database encryption is opt-in. In the managed desktop node, **Administración
  → Protección de datos** generates a random 256-bit key, stores it in Windows
  Credential Manager (`lat.pymeshub.desktop` / `fleet-db-key`), restarts the
  sidecar with the key over stdin (`FLEET_DB_KEY_STDIN`, never in
  `fleet-node.json`, environment variables, arguments or logs) and lets the
  node encrypt an existing plaintext database in place. Self-hosted nodes use
  `FLEET_DB_KEY_FILE` (recommended) or `FLEET_DB_KEY`.
- Admin authentication is a single bearer secret, **not** multi-user RBAC. The
  role preview in the Administration view is session-only UI state, not an
  authentication boundary, an OS security boundary, or a substitute for
  separate accounts.
- The Fleet Node speaks HTTP. Direct exposure should stay on loopback or sit
  behind an HTTPS reverse proxy that sets an authoritative public origin. Never
  rely on `X-Forwarded-*` headers, loopback peer addresses, or a tunnel hostname
  for authorization.
- Database encryption (`rusqlite` with SQLCipher + vendored OpenSSL) is
  **opt-in**; the managed desktop exposes it as a one-click action. Without a
  key the node runs plaintext SQLite, logs a startup warning, and restricts
  database files to 0600 on Unix; keep the database on local disk (WAL mode is
  not safe on network filesystems).
- With a key configured the node applies `PRAGMA key` to every connection,
  requires SQLCipher support, fails closed on a missing or wrong key (never
  recreating or deleting the database), and migrates a plaintext database in
  place through `sqlcipher_export()` into an atomically renamed encrypted file
  (the original is left intact on failure, no plaintext backup is kept).
- Losing the key makes the encrypted database unrecoverable. Backups use
  SQLite's backup API (`fleet backup`, WAL-safe) and keep the source
  encryption; store the key separately from the backup. `fleet decrypt` and the
  sidecar maintenance mode `fleet-node decrypt-db` (key over stdin) decrypt in
  place for operator/support flows; encrypting or decrypting requires stopping
  the node first.
- The authenticated admin endpoints `GET /fleet/v1/admin/storage` (reports
  `encrypted`) and `POST /fleet/v1/admin/shutdown` (graceful stop used by the
  managed desktop restart) require the admin bearer token. Volume encryption,
  a separate service account where possible, OS permissions, and protected
  backups remain required for plaintext deployments.

### Courier credentials: JWS and DPoP

The Fleet Node consumes courier credentials signed by the configured identity
issuer and verifies them strictly:

- Credentials must be compact JWS using **ES256 only**. `alg: none`, HS/RS
  algorithms, and headers carrying embedded key or critical-extension
  parameters (`jwk`, `jku`, `x5u`, `x5c`, `crit`, `b64`) are rejected. Keys are
  accepted only from the configured issuer JWK/JWKS.
- The JOSE header and claims must carry the expected credential type. The Node
  checks exact issuer, audience, agency and node bindings (rejecting cross-tenant
  credentials), verified status, verification epoch, required scope, subject and
  token ID, and time bounds with a small clock skew allowance.
- Each credential carries a confirmation key thumbprint that must match the
  DPoP proof key.
- DPoP proofs follow RFC 9449: compact ES256 JWS with the DPoP type, a public
  P-256 JWK (a private key parameter is rejected), matching HTTP method and
  normalized target URI, a bounded issue time, optional access-token hash, and a
  thumbprint bound to the credential or session.
- `(jti, jkt)` replay state is checked and recorded before any business lookup.
  A reused proof is rejected. Retrying a join or session requires a fresh DPoP
  proof.
- A successful session exchange returns an opaque 256-bit session token. Only
  its SHA-256 is stored. The session is valid for at most five minutes and never
  past the credential expiry, is bound to the device key thumbprint, and is
  replaced when a new session is opened for that device. Revoking a courier
  revokes devices and sessions immediately.

### Invitations, QR codes, and tokens

- An invite token is generated from 32 random bytes (256 bits) and stored only
  as a SHA-256 hash. The default lifetime is 600 seconds; an administrator may
  request a shorter lifetime down to one second, never longer than ten minutes.
- The clear-text token, join URL, QR modules, and QR SVG appear only in the
  creation response. List and revoke responses never return the token or hash.
  The desktop keeps invite QR/token material in memory only; it is not written
  to preferences or logs.
- Redemption requires an authenticated mobile app session plus the signed
  courier credential and a fresh DPoP proof. Invite consumption, membership and
  device creation, and retry idempotency are committed atomically. Revoked,
  expired, already-consumed, unknown, and revoked-member cases are refused.
- A QR image, join URL, or clipboard copy is effectively a short-lived
  credential. Share it only with the intended courier, keep it off public
  issues and chat logs, revoke it if it leaks, and let it expire if it is no
  longer needed. Screenshots and clipboard managers may retain it beyond the
  app's memory.

### Local sessions, tokens, and account storage

- The desktop stores the Backend bearer session token in **Windows Credential
  Manager** (generic credential service `lat.pymeshub.desktop`, account
  `api-bearer`), encrypted by Windows with the signed-in user's credentials.
  A legacy plaintext `cloud-token.txt` is read once to migrate into the
  credential store and then deleted; release builds never write the token to
  disk in plaintext. The signed-in email and role live in `session.txt`.
  Signing out deletes the stored credential and session file and makes a
  best-effort server-side sign-out; an unauthorized response also clears the
  stored token.
- In local/headless fallback mode only, `accounts.txt` stores email, role,
  verification status, a salted PBKDF2-HMAC-SHA-256 password digest, and a
  verification-code digest. Raw passwords are not written. `email-outbox.txt`
  is a local verification preview. This fallback is for headless snapshots,
  scripts, and tests; interactive builds use the configured Backend and should
  not treat the local fallback as production authentication.
- Local files are not encrypted at rest by the application. Protect the user
  account with OS access controls, full-disk or volume encryption, screen lock,
  and backups. Do not copy or sync the configuration directory, token files, or
  `fleet-node.json` to shared locations. If a token or admin secret leaks, sign
  out or rotate/revoke the credential on the relevant service immediately.
- Clear-text Fleet invite tokens/QR data, env-supplied remote Fleet tokens, and
  OAuth/passkey handoff state remain in memory. Update state and logs contain
  local launcher/helper diagnostics only and should still be reviewed before
  sharing.

### OAuth, passkey, and deep-link handoff

- Google, Apple, and passkey sign-in happen in the system browser, not in an
  embedded webview. Passkey/WebAuthn prompts are owned by the public website
  origin and the OS platform authenticator; the desktop app does not receive
  passwords, private keys, or biometric data.
- The app generates a pending attempt value, keeps it in memory, and requires
  the returning flow to match it. The attempt is a flow-correlation guard, not
  a bearer secret.
- Auth return deep links use the app's registered custom URI scheme and only
  the expected Google or desktop handoff paths are accepted. The link carries a
  short-lived, one-time ticket, not a bearer session token. The ticket is
  exchanged directly with the Backend over HTTPS for a session. The app
  validates ticket length, requires a pending attempt for the exchange,
  consumes the attempt on a successful return, and rejects links when no
  matching attempt is pending.
- Custom URI schemes are not exclusive to one application: another local app
  or web page can invoke the same scheme. The security boundary therefore
  depends on the Backend enforcing short ticket lifetime, one-time use, and
  attempt binding, plus browser/provider origin checks. Users should complete
  only sign-in flows they started and should not paste or share return URLs,
  ticket values, or screenshots. Cancel and report unexpected sign-in prompts.

### Fleet transport and retention

- The Fleet Node's `direct` transport serves HTTP on its bind address (loopback
  by default). Public direct deployments are expected to terminate TLS at a
  reverse proxy and configure the public origin used for DPoP `htu` checks.
- The optional OpenTunnel transport is a blind TLS tunnel to the local loopback
  listener. TLS terminates in the Node process; the tunnel relay does not see
  plaintext or the Node TLS key. The derived public origin is validated against
  tunnel status and used for DPoP `htu`; a tunnel hostname is never treated as
  authentication.
- The Node keeps only the latest position plus a rolling ten-minute GPS trail
  for the agency map. Trail data is purged automatically and on retention
  sweeps; ending a shift or revoking a courier deletes the latest position and
  trail. Raw GPS samples and the rolling trail are never replicated to the
  Backend.
- Report replication to the configured Backend, when enabled, carries
  membership, shift summaries, incidents (description and explicit report
  coordinates), audit, and aggregated metrics. The Backend's default report
  retention is 90 days, configurable from 7 to 365 days. Node-side retention
  sweeps remove stale latest locations, expired sessions and replay/idempotency
  records, old invites, events (24-hour default), audit rows (180-day default),
  and resolved/dismissed incidents (180-day default). Administrators can also
  delete selected retained datasets manually.
- CSV reports are copied to the clipboard with formula-injection mitigation;
  the app does not export CSV files to disk.

## Known scope boundaries

These are deliberate current limits, not hidden guarantees:

- Admin authentication is one bearer token, not multi-user RBAC; role preview is
  UI-only.
- Remote revocation-feed polling is not implemented. Local revocation of
  invites, members, devices, and sessions is immediate and transactional, and
  verification epochs are checked on every credential/session exchange.
- Per-device rate limiting is not yet enforced beyond request/batch caps and
  bounded live channels.
- The Node's HTTP listener requires a TLS-terminating proxy or OpenTunnel for
  public deployments. Keep it on loopback unless the surrounding network is
  trusted.
- Local configuration and token files are not encrypted by the application;
  OS permissions and volume encryption are required for at-rest protection. The
  Fleet Node SQLite database is encrypted only when the opt-in SQLCipher key is
  configured (or the managed desktop's one-click protection is enabled); its
  key lives in Windows Credential Manager on the managed node.
- The account/marketplace Backend is not part of this repository. Its operator
  is responsible for server-side authentication, authorization, logging,
  retention, patching, and incident response. A self-hosted Fleet Node operator
  is responsible for that deployment.
- Map, geocoding, tile, GitHub, OAuth-provider, Windows, and tunnel-relay
  services are third parties. Report issues in those services to their
  operators.

## Release and test invariants

Before a security-sensitive change is accepted, the relevant automated checks
must remain green:

- Updater: embedded public-key sanity, manifest signature and tamper rejection,
  SHA-256 vectors, version comparison, artifact size/URL validation,
  staging/commit tamper tests, and launcher rollback tests.
- Fleet: JWS algorithm/key/claim/tenant checks, DPoP proof and replay checks,
  invite expiry/revocation/one-time behavior, cross-tenant rejection, admin
  bearer enforcement, WebSocket origin/token handling, and retention behavior.

Tests generate ephemeral keys and tokens at runtime. No production secret or
private key is stored in this repository.
