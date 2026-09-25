# 112 — Web Billing and entitlement gating through the Runtime

Type: task
Status: ready-for-agent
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
