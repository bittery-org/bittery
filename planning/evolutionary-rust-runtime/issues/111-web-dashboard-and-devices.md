# 111 — Web Dashboard from local data, and Devices through the Runtime

Type: task
Status: claimed
Blocked by: 109
Spec: ../web-residual-runtime.md

## Contract

- `components/dashboard/vaults-card.tsx` and `stat-strip.tsx` read Vaults and counts from
  `useRuntimeItemsView()` and `deriveDashboardStats` (109) instead of `apiQueries.vaults.list` and
  `apiQueries.vaults.stats`. The Team indicator comes from the Account's display identity.
- Add closed `ReadDeviceSessions { account_id }` for `GET /api/v1/sessions`, used by
  `devices-card.tsx`, `stat-strip.tsx` and `settings/device-management.tsx`, with an
  offline-unavailable state.
- Add `RenameDeviceSession` and `RevokeDeviceSession` on the closed-mutation pattern. They are
  online-only and never queued. Core refuses to revoke the current Session with a typed outcome;
  renaming the current Session stays allowed.

## Acceptance

RED first: after Runtime Sign-in the Dashboard shows no Vaults and `/api/v1/sessions` returns 401.
GREEN: `tests/e2e/settings.spec.ts` → `the devices tab lists every session, renames this one and
revokes another` passes with no 401. A Dashboard browser case shows the correct Vault and Item
counts, and still shows them offline. Core tests cover session routes, current-Session revoke
refusal, connection-required mutation outcomes and fences. Then the spec's full checks.

## Comments

2026-09-25 implementation integrated on `web-residual/integration` after independent static review
(two rounds, rebuilt on 110/112). Dashboard Vaults and Item counts derive from the Runtime Replica
(`useRuntimeItemsView`, `deriveDashboardStats`, per-Vault `deriveDashboardVaults`) and render
offline; Device Sessions are a closed online-only read, and rename/revoke are online-only commands
built on the shared `ForegroundServerFlow`. Core refuses to revoke its own Session without any HTTP
and refuses a Server-marked current Session; renaming the current Session stays allowed. A lost
command reply is safe to repeat and every answered outcome re-reads the list. Known gap: on the
Dashboard an offline or failed device count both show "—"; Settings distinguishes them. No check
has been run yet: per the maintainer's request (disk space) every build, test and CI gate runs once
on the integrated `pivot/rust-client-core` after 114. Status stays `claimed` until then.
