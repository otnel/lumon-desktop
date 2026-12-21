---
name: principal-engineer-directive
description: Plan and verify changes in PymesHub while preserving existing behavior, tenant isolation, and reviewable diffs. Use before changing this repository's code.
---

# PymesHub engineering workflow

1. Read the current files, callers, relevant tests, and git status. Package manifests and implementation are authoritative when older stack descriptions disagree.
2. Identify the user-visible outcome and affected API contracts. For API/client/persistence work, read [API compatibility](../../../../../docs/technical/architecture/api-compatibility.md) and classify changes as additive or breaking before editing. Preserve the full requested scope; implement it in reviewable increments.
3. Budget the diff around the affected feature. Avoid unrelated formatting, removing working features, and replacing whole services to simplify a small fix. Reassess large diffs against the outcome rather than imposing an arbitrary line limit.
4. Verify with the relevant package's existing checks and behavioral tests. UI changes also need rendered checks at phone widths, keyboard operation, long content, and reduced motion. Report unavailable verification honestly.
5. Review the final diff for regressions and secrets before committing. Follow the repository's master-branch and pull-before-push rules. Do not deploy merely to validate a local change.

## Release and data invariants

- Use `packages/trpc-api` (Cloudflare Worker, tRPC, Drizzle/D1) as the backend. The legacy `apps/api`, REST backend, Prisma/PostgreSQL and BullMQ were retired on 2026-11-28. Trace an old dependency to plan its Worker connection without deleting unrelated functionality.
- Installed apps are independent releases. Keep `/trpc` and `/v1/trpc` on v1; they currently share a router. Breaking changes require a separate versioned router/adapter with the old contract retained. Optional additions must preserve omitted-field behavior; extra response fields require tolerant old readers. Preserve validation, errors, serialization, money units, order states and workflow semantics, not just types.
- Keep released contract baselines immutable. Add coverage for newly released additive contracts without discarding earlier coverage. Run `pnpm --filter api check:compatibility` plus affected behavioral tests with actual old payloads; never bypass the Wrangler gate to ship a failing change.
- Sequence persistence changes as expand, backfill, server deploy, client release. Preserve v1 and rollback-compatible data; never rewrite applied migrations or assume local SQL reached remote D1. Verify the target account/environment and actual remote migration state. Before destructive or bulk data changes, establish a recoverable backup and restore procedure; a partial frontend export is not a complete database/media backup.
- Authorization remains server-side for every contract and resource: session, role, tenant membership and ownership. Compatibility never excuses an authorization bypass. Check cross-tenant/anonymous access when changing guards or resource queries.
- Preserve atomic writes, idempotency and concurrency controls around orders, payments, inventory and delivery assignment. A receipt upload is not payment confirmation. Do not reinterpret historical amounts or emit success effects for an uncommitted write.
- Scope changes to the user's authorization and preserve unrelated workspace edits. Frontend-only work must not silently change API/DB. Do not expose secrets or unnecessary personal/location data in logs or artifacts.
- Distinguish typecheck/tests, dry-run, remote migrations, deployed Worker and live smoke verification in reports. Deploy the server before dependent clients and identify a code rollback path that retains expanded data. Do not claim end-to-end success from compilation alone or CI success from an unexecuted workflow.

Design direction comes from the current user request and repository DESIGN.md. Existing colors and layouts are revisable design decisions, not engineering invariants.
