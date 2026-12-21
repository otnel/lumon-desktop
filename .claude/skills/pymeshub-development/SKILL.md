---
name: pymeshub-development
description: Implement PymesHub web and API features using the repository's actual auth, routing, permissions, and design contracts. Use for changes within this monorepo.
---

# PymesHub development

Read repository AGENTS.md and the files affected by the change. Follow the root pnpm workspace; inspect package.json for current versions and scripts.

- Web: apps/web/client/src; React, wouter, Tailwind, Radix primitives, TanStack Query. Reuse existing components when their interaction model fits the requested design.
- Backend: use only `packages/trpc-api/src/routers`, `src/services`, `src/context.ts` and `src/trpc.ts`; shared payload schemas live in `packages/shared`. The legacy `apps/api`, REST endpoints, Prisma/PostgreSQL and BullMQ were retired on 2026-11-28. If a screen still calls the old backend, trace that dependency and implement its Worker tRPC connection within the authorized scope instead of adding more legacy calls.
- Mobile API transport: `apps/mobile/lib/trpc/provider.tsx`; courier background transport: `apps/mobile/lib/courier-tracking.ts`. Trace both when changing delivery/auth contracts. Reuse the transport for the target surface; do not invent another backend or proxy.
- Auth: web `client/src/hooks/use-auth.ts` owns a shared in-memory user; use `refreshUser` after profile changes. Mobile session state lives in `apps/mobile/lib/auth/session.tsx`, with role resolution in `apps/mobile/lib/role.ts`. Resolve session/role before routing and preserve each role's home after restart. A failed session request is not proof of logout. Clear or reset user-scoped state through the existing lifecycle when switching accounts; invalidating one query alone does not reset auth or tracking.
- Routing: verify App.tsx and hooks/use-workspace-location.ts. Use pathname links through wouter, preserving workspace routing.
- Permissions: lib/permissions.ts controls presentation; backend guards remain authoritative. Distinguish feature availability, user permissions, and local display preferences.
- Styling: consult repository DESIGN.md for the current product direction. The user's requested mobile redesign supersedes old visual conventions. Keep marketing and authenticated app styling scoped separately.
- No production mock data. Provide honest loading, empty, denied, error, and retry states for real API calls.
- D1 schema: `packages/db/src/schema.ts`, `auth-schema.ts` and `packages/db/migrations/`. Inspect the schema and migration history before changes. Never rewrite applied SQL or assume schema files describe production state. Before Worker/config changes, load the relevant Cloudflare skill; do not turn ordinary frontend work into a backend change.

## Installed-client compatibility

Read [API compatibility](../../../../../docs/technical/architecture/api-compatibility.md) before changing API contracts, validators, shared schemas, persistence or client transports.

- `/trpc` and `/v1/trpc` are v1, currently mounted on the same router. Keep both stable; implement a separate router/adapter for a breaking v2. App/store versions, Expo runtime versions and Worker `API_VERSION` are not wire-contract selectors.
- Prefer optional inputs with unchanged omitted behavior, new procedures and extra response fields old readers tolerate. Keep old fields, types, units, enum/status values, defaults, errors, sorting/pagination and workflow meanings. A valid TypeScript change can still break installed clients.
- Do not overwrite `contracts/v1.d.ts` or `contracts/v1-inputs.json` to accept a regression. Retain released baselines, and add coverage for newly released additive features. Exercise raw old payloads, SuperJSON batches and background requests where affected; current client validation can conceal old-client failures.
- Database rollout is expand, backfill, server, client. Retain old columns/meanings for v1 and rollback; apply remote migrations before dependent code. Preserve auth, file, socket and deep-link contracts separately from tRPC versioning.
- Older business/courier registrations may omit SINPE. Configure a real receiving account before SINPE collection; never fabricate an account or skip payment verification for compatibility.

## High-impact product safeguards

- Backend guards are authoritative: reuse the appropriate procedure and verify ownership/membership for the actual resource. Include anonymous, wrong-role and other-tenant cases when access changes. Downloads and realtime/background paths need the same authorization discipline.
- Keep order/payment amounts server-calculated in their existing currency/units. Keep merchant products and courier delivery amounts distinct. Receipt upload is evidence, not recipient confirmation; preserve payment recipients, expected-version checks and valid order transitions.
- Preserve existing atomic D1 batches and idempotency keys. Test repeated requests and competing updates when changing order creation, stock, payment or courier assignment. Never retry a mutation automatically against a different API version or report success before persistence succeeds.
- Use bounded queries/pagination and existing cache/polling lifecycles. Avoid per-row network requests, unbounded lists and caches that mix users/tenants. Do not log secrets, receipts or unnecessary identity/precise-location data; keep support correlation IDs usable without exposing internals to users.
- Changes to permissions, price calculation or payment rules need behavioral regression tests; schema/type checks cannot prove those meanings. Fix security defects without preserving an unsafe access path for old clients.

## Verification by affected package

Inspect current scripts before running checks; use only the packages affected by the change.

- Worker API: `pnpm --filter api check:compatibility`, affected `bun test` files from `packages/trpc-api`, and `pnpm --filter api build` for a production dry-run. Production/staging Wrangler custom builds run the compatibility gate; do not bypass it. Expand to the full API suite when shared behavior warrants it.
- Mobile: `pnpm --filter mobile check-types` and relevant tests; use emulator/device checks for native lifecycle, permissions and interactions. Native dependencies/assets and runtime compatibility may require an installed native build; an Expo export alone does not verify them.
- Web: `pnpm --filter rest-express check`, relevant tests and `pnpm --filter rest-express build` as appropriate. Render affected UI at phone/desktop widths and check interaction states when changing UI.
- For an authorized release, check remote D1 separately from the Worker deployment, deploy server before dependent clients, then perform non-destructive live smoke checks. Verify actual CI execution rather than assuming an existing workflow ran. Report local checks, dry-run and live checks separately; a green build does not prove end-to-end behavior, authorization or accessibility.

Incident constraints from AGENTS.md: preserve WhatsApp service methods, conversation cache bypasses and polling; avoid speculative API/type names and broad code deletion. Inspect any referenced pre-push script before running it; do not invent missing scripts.
