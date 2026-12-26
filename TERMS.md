# Terms of Use for Lumon Desktop

**Last updated:** 2026-12-25

These Terms of Use ("Terms") govern your use of the Lumon Desktop application,
the optional self-hosted Fleet Node software under `fleet/`, and any
deployment-specific service made available with them (together, the "App").
They are written to be **operator-neutral**: a build may be configured to use a
configurable external account and marketplace backend (the "Backend"), and the
optional Fleet Node may be self-hosted or operated by a third party.

By installing, accessing, or using the App, you agree to these Terms. If you do
not agree, do not use the App. If you use the App for an organization, you
confirm that you have authority to accept these Terms for that organization.

## Deployment operator notice

Before offering the App, the distributor or Backend operator must publish its
own terms identifying its legal name, registered address or region, support
contact, legal/privacy contact, Backend endpoints and hosting regions, any
operator-specific policies, and the effective date of those terms. If no
operator terms are available for your build, ask the distributor or Backend
operator who controls the service before using it.

## Relationship to the software license

Lumon Desktop is **source-available**, not OSI-approved open source. Use of the
source code and accompanying files is governed by the MIT License in
[`LICENSE`](LICENSE) together with the usage restriction in
[`NOTICE.md`](NOTICE.md). Those documents remain in force and control your use
of the source code. Nothing in these Terms grants you additional rights to the
source code or removes the `LICENSE` or `NOTICE.md` conditions. If these Terms
conflict with `LICENSE` or `NOTICE.md` regarding source code, those documents
control.

Third-party components included in or used by the App remain under their own
licenses and notices. Third-party services are governed by their own terms.

## Eligibility and accounts

- You must be at least 18 years old to register or use an account. Registration
  asks you to confirm this and to accept applicable terms and privacy notices.
- Provide accurate account information and keep it current. Do not impersonate
  another person or use someone else's credentials.
- Keep your password, passkeys, browser session, device, deep-link return URLs,
  admin tokens, and Fleet invite QR codes/links secure. You are responsible for
  activity through your account or deployment credentials, to the extent
  permitted by law.
- Notify the relevant Backend or Fleet operator promptly if you believe a
  credential, session, or invite has been compromised.
- Local account/headless fallback mode is for previews, scripts, and tests and
  is not a production identity service.

## Acceptable use

You agree not to:

- Violate any applicable law, regulation, or third-party right, including
  privacy, location-tracking, consumer, and labor obligations
- Access or attempt to access another person's account, device, location,
  Fleet Node, Backend data, or invite without authorization
- Bypass or interfere with authentication, authorization, update signature
  verification, SHA-256 checks, rollback, invite expiry/revocation, retention,
  rate limits, or transport protections
- Spoof courier identities, GPS positions, credentials, DPoP proofs, admin
  tokens, or invite codes, or forge or replay authentication handoffs
- Disrupt or overload the Backend, a Fleet Node, map services, or other
  infrastructure, or run denial-of-service, spam, or abusive automated activity
- Upload or transmit malware, or use the App for fraud, harassment, unlawful
  surveillance, or other harmful activity
- Violate the terms of third-party map, geocoding, tile, OAuth/passkey, GitHub,
  or tunnel services

The App's source license permits certain acts with respect to the source code;
these Terms do not limit rights granted by `LICENSE` and `NOTICE.md`. The
restrictions above concern your use of the App and services, not your rights
under the software license.

## Marketplace, orders, and payments

The App is a client for a marketplace and operational tools. Catalog snapshots,
photos, descriptions, prices, stock, hours, promotions, reviews, and merchant
information may come from a bundled snapshot, local merchant records, or the
Backend and may be incomplete, delayed, or out of date. Confirm critical
information with the merchant or operator before relying on it.

- Orders, deliveries, payments, refunds, and merchant services are handled by
  the relevant merchant and Backend operator, not by the project maintainers.
- The App may display SINPE Móvil or cash instructions. The App does not process
  card payments, hold funds, or act as a payment processor. The card option is
  disabled.
- The Backend operator and merchants are responsible for their own pricing,
  taxes, fulfillment, cancellations, refunds, disputes, and consumer
  disclosures.
- Nothing in these Terms excludes or limits mandatory consumer rights that
  apply to you.

## Location, maps, Fleet Node, and safety

Location data, maps, routing hints, estimated distances, delivery status,
courier positions, and Fleet metrics can be inaccurate, delayed, stale, or
unavailable. The App marks stale or disconnected GPS explicitly and may show
"Sin señal" or no-service states. Map data is provided by third parties under
their attribution and terms.

- **Not an emergency service.** Do not rely on the App, maps, GPS, chat, or
  Fleet views for emergency response, medical emergencies, or safety-critical
  dispatch. Contact local emergency services directly.
- **Courier admins and Fleet operators** are responsible for lawful location
  tracking, obtaining any required notices and consents, limiting access to
  admin credentials and the node database, configuring retention, and complying
  with applicable employment, privacy, and transport laws.
- **Self-hosted Fleet Node operators** are responsible for their deployment,
  network exposure, TLS/reverse-proxy configuration, credential protection,
  backups, retention settings, and any reports they send to a Backend.
- Managed node setup creates local credentials and starts a sidecar on your
  machine; protect the configuration directory and database as described in
  [`PRIVACY.md`](PRIVACY.md) and [`SECURITY.md`](SECURITY.md).

## Updates

On Windows x64, the App can check GitHub Releases for a newer signed version,
verify the manifest signature and artifact integrity, stage downloads, and
install updates with startup rollback for an unconfirmed version. Automatic
checking can be disabled in settings. Do not disable or bypass update
verification.

Updates may change or remove features, and not all versions remain available.
Older versions and modified builds are unsupported as described in
[`SUPPORT.md`](SUPPORT.md) and [`SECURITY.md`](SECURITY.md). Development
overrides for update URLs or install roots are not intended for production use.
The project does not guarantee that updates or releases will continue
indefinitely.

## Third-party services

The App integrates with or links to third-party services, including the
configured Backend, OpenStreetMap Nominatim, OpenStreetMap tile services, Esri
map services, GitHub Releases, Google/Apple/passkey authentication, and
OpenTunnel transport if enabled. These services are operated by third parties
under their own terms and privacy notices. The project maintainers do not
control them and are not responsible for their availability, content, accuracy,
security, or practices. Your use of those services may be subject to separate
agreements, quotas, and attribution requirements.

## Disclaimers

To the maximum extent permitted by applicable law, the App and source code are
provided **"as is"** and **"as available"**, without warranties of any kind,
whether express, implied, or statutory, including implied warranties of
merchantability, fitness for a particular purpose, title, non-infringement,
accuracy, availability, security, or uninterrupted operation.

The project maintainers and deployment operators do not warrant that the App
will be error-free, secure, or uninterrupted, that data will not be lost or
corrupted, that catalog or location data is accurate, or that defects will be
corrected. Some jurisdictions do not allow certain warranty exclusions, so
parts of this section may not apply to you.

## Limitation of liability

To the maximum extent permitted by applicable law, the project maintainers, the
deployment operator, and their contributors, suppliers, and licensors will not
be liable for any indirect, incidental, special, consequential, exemplary, or
punitive damages, or for loss of data, profits, revenue, goodwill, business, or
use, arising out of or related to the App, your use of or inability to use the
App, unauthorized access, service interruption, or reliance on maps, location,
catalog, order, or Fleet data.

This limitation applies whether the claim is based on warranty, contract, tort,
statute, or any other theory, even if a party was advised of the possibility of
such damages. Nothing in these Terms excludes or limits liability that cannot
be excluded or limited under applicable law.

## Indemnity

To the extent permitted by law, you agree to indemnify and hold harmless the
project maintainers, the deployment operator, and their contributors, officers,
and agents from third-party claims, liabilities, damages, losses, and expenses
(including reasonable legal fees) arising from your misuse of the App, your
violation of these Terms, or your violation of another person's or entity's
rights.

## Termination

- You may stop using the App at any time and delete local data as described in
  [`PRIVACY.md`](PRIVACY.md).
- A Backend or Fleet operator may suspend or terminate access to its deployment
  for misuse, legal reasons, security risk, or operational reasons, subject to
  applicable law and any separate agreement with you.
- The project may change, suspend, or discontinue development, releases, or
  maintained versions as described in [`SUPPORT.md`](SUPPORT.md).
- Sections that by their nature should survive termination—including license
  terms, disclaimers, liability limits, indemnity, and governing-law
  provisions—survive.

## Governing law and disputes

Governing law and venue are deployment-specific and must be stated in the
operator's own notice. If the operator has not specified a governing law or
venue, nothing in these
Terms prevents you from exercising rights or seeking remedies that are
mandatory under the law that applies to you, and any dispute should first be
raised with the relevant operator. If you operate a deployment, you are
responsible for choosing and disclosing an appropriate governing law and venue,
while respecting mandatory consumer protections.

## Changes to these Terms

These Terms may be updated as the App changes. The updated version will be
posted in the repository with a new effective date, and material changes will
be reflected in release documentation where appropriate. An operator may also
provide its own terms for its Backend or Fleet deployment. Continued use after
an update means you accept the updated Terms, to the extent permitted by law.
If you do not agree, stop using the App.

## Severability and entire agreement

If any provision of these Terms is found unenforceable, the remaining
provisions remain in effect, and the unenforceable provision will be limited to
the minimum extent necessary. These Terms, together with `LICENSE` and
`NOTICE.md` and any operator-specific terms that apply to you, form the entire
agreement regarding the App, except where mandatory law provides otherwise.

## Contact

For account, order, privacy, Fleet deployment, or legal questions about a
particular deployment, contact the operator using the notice at the top of
these Terms. For repository documentation and code issues, use GitHub Issues;
for security issues, follow [`SECURITY.md`](SECURITY.md); for conduct issues,
follow [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

The deployment operator must publish its own operator notice and governing law
before offering the App to users.
