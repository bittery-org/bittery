# 112 — Web Billing and entitlement gating through the Runtime

Type: task
Status: claimed
Blocked by: 109
Spec: ../web-residual-runtime.md

## Contract

- Add closed `ReadEntitlements`, `ReadBillingStatus` and `ReadAttachmentUsage`, reusing the existing
  `TeamPageHttpRoute::Entitlements` and `BillingStatus` requests where they apply.
- Callers: sidebar, `lib/route-guards.ts`, `hooks/use-runtime-item-attachments.ts`, admin and
  `routes/_app/billing.tsx`.
- Entitlements are online-only. If they cannot be read, the route guard and attachment limits treat
  the gated feature as unavailable. They never fall back to allowed or denied.
- Add `StartBillingCheckout { account_id, plan }` and `OpenBillingPortal { account_id }` returning a
  typed `{ url }`. Core rejects anything but an absolute `https` URL and applies no domain allowlist.
  The billing route navigates. The `?checkout=success` return invalidates the three read hooks.
- Signup's checkout call is not in scope; 116 moves it.

## Acceptance

RED first: after Runtime Sign-in, `/billing` and the sidebar entitlement state fail with 401.
GREEN: the billing page renders plan, status and attachment usage from the real Server with no 401.
Checkout and portal return a URL the page navigates to, verified against a stubbed provider URL.
Core tests cover the `https`-only check, typed problems, offline-unavailable gating and fences.
`tests/e2e/admin.spec.ts` → `an unentitled account is redirected off /admin to /billing` still
passes. Then the spec's full checks.

## Comments

2026-09-25 implementation integrated on `web-residual/integration` after independent static review
(two rounds, rebased onto 110). Entitlements, billing status and Attachment usage are closed
online-only reads; checkout/portal return a Core-validated absolute `https` URL (no allowlist; no
userinfo). Every non-`ready` entitlement state makes the gated feature unavailable: route guards
reject into the shared `ServerReadRouteError` (offline or failed), never allowed or redirected as
unentitled, and a guard retry refetches a failed read. Core de-duplication: one single-renewal helper
(`settle_with_one_renewal`) and `ForegroundServerFlow` now back 110's and 112's commands; 107-owned
modules are untouched. No check has been run yet: per the maintainer's request (disk space) every
build, test and CI gate runs once on the integrated `pivot/rust-client-core` after 114. Status stays
`claimed` until then.
