# 120 — Travel unlock-policy check through the Runtime

Type: task
Status: needs-triage
Blocked by: 114
Spec: ../web-residual-runtime.md

## Contract

`apps/web/src/providers/account-runtime-provider.tsx` → `ClientRuntime` →
`AccountSessionManager.verifyUnlockPolicy` builds a stored-token legacy client to check Travel mode
policy on refresh and unlock. After Runtime Sign-in there is no legacy token, so the check silently
does nothing; after a legacy Session (116's current Signup/Recovery) it still sends. Replace it with
the Runtime's own Travel policy reconciliation ([71](71-runtime-travel-management-and-erasure.md)),
or remove it if Core already enforces the same policy for Runtime Accounts.

## Before ready-for-agent

Establish what the check protects today, whether Core's Travel reconciliation already covers it for
every unlock path, and what remains for legacy-Session Accounts until 116.

## Comments

2026-09-25 opened from 114's executable caller inventory; the maintainer chose follow-up tickets.
