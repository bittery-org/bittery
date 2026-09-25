# 110 — Web identity from local data and ReadCurrentUser

Type: task
Status: claimed
Blocked by: 109
Spec: ../web-residual-runtime.md

## Contract

Replace the non-ceremony `apiQueries.auth.me` callers: sidebar, `routes/_app/home.tsx`,
`routes/_app/settings/index.tsx`, `components/settings/device-setup-dialog.tsx`,
`hooks/use-import-onboarding-state.ts`, admin and billing. The ceremony dialogs stay with 115.

- Name, email, Team name and avatar, and Secret Key hint come from the unlocked Account's
  `AccountStatus.display_identity`, through one composed hook in `client-runtime/react`. They render
  offline.
- Add closed `ReadCurrentUser { account_id }` for fields only the Server holds (for example role and
  Recovery Key status), reusing `TeamPageHttpRoute::User`'s request and 105's typed problems and
  fences. Callers use it only for those fields, with an offline-unavailable state.
- Return no `encryptedPrivateKey` or other key material to the host. 115 owns that need inside Core.

## Acceptance

RED first: after Runtime Sign-in, `tests/e2e/settings.spec.ts` → `the account tab shows the
identity signup created, and offers no way to rename it` shows the current empty identity. GREEN:
it renders name, email and Secret Key hint with no 401 from `/api/v1/users/me`, and after going
offline the Account tab and sidebar still render identity. Core tests cover `ReadCurrentUser` routes,
typed problems, offline-unavailable and lock/cancellation fences. Regenerate contracts under ADR
0012, then the spec's full checks.

## Comments

2026-09-25 maintainer decision: ticket 115's ceremony dialogs (change-email, change-password,
regenerate-secret-key, regenerate-recovery-key, setup-recovery-key) fetched `/api/v1/users/me` on
mount even while closed, so the Account tab produced a 401 after Runtime Sign-in regardless of this
ticket. Each dialog now runs that query only while open (`enabled: open`); nothing else in them
changes, and their ceremonies remain legacy until 115.

2026-09-25 implementation integrated on `web-residual/integration` after independent static review
(two rounds). `ReadCurrentUser` returns only `role` and `hasRecoveryKey`; identity comes from
`AccountStatus.display_identity` through `useRuntimeAccountIdentity`. An unreachable Server reads as
offline (no toast), and `/admin`/`/billing` render an explicit offline-unavailable or failed state.
Import onboarding flags are now keyed by Account, so previously dismissed flags reappear once. No
check has been run yet: per the maintainer's request (disk space) every build, test and CI gate
runs once on the integrated `pivot/rust-client-core` after 114. Status stays `claimed` until then.
