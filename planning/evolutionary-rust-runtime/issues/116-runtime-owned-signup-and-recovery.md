# 116 — Runtime-owned Signup and Recovery

Type: task
Status: needs-triage
Blocked by: 108
Spec: ../web-residual-runtime.md

## Contract

Signup (`apps/web/src/hooks/use-signup-form.ts`) and Recovery (`apps/web/src/routes/_auth/recover.tsx`)
still finish through `storeLoginSessionOwned`. It writes the Session token, master unlock key,
Vault keys and encrypted private key into the legacy store, and the Runtime never adopts the new
Account. Move key generation, SRP registration or recovery, and first-Session establishment into
Core, installing the Account directly in the Runtime. Signup's paid-plan checkout then uses 112's
`StartBillingCheckout`. Delete `storeLoginSessionOwned` once it has no callers.

## Before ready-for-agent

Write a focused specification with independent review covering key generation ownership, the
Signup and Recovery ceremonies, first-Session adoption, lost-response replay, invitation Signup and
the self-hosted paths. Baseline browser suites: `auth-signup.spec.ts`, `auth-recovery.spec.ts`,
`runtime-recovery.spec.ts`, and `smoke.spec.ts` → `signup, vault, item, sign out, full sign-in`.
May run in parallel with 115.
