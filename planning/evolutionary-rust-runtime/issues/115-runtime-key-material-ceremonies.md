# 115 — Key-material ceremonies through Core

Type: task
Status: needs-triage
Blocked by: 108
Spec: ../web-residual-runtime.md

## Contract

Move change-email, change-password, regenerate-Secret-Key, and setup/regenerate-Recovery-Key into
Core-owned foreground ceremonies. Today `components/settings/change-password-dialog.tsx` and its
siblings read the Secret Key from legacy storage (`storage.getStoredSecretKey()`), the encrypted
private key from `/api/v1/users/me` and every Vault key from `/api/v1/vaults`, then re-wrap them
with `usePlatformCrypto` in JavaScript before posting. After the Runtime cutover those legacy owners
are not authoritative.

Core must derive and re-wrap key material without returning private keys to the host, and own
the Server submission. It must also define crash/retry semantics for Session invalidation and
Recovery-data invalidation. No credential export or legacy key mirror.

## Before ready-for-agent

Write a focused specification with independent review, as
[107](107-runtime-recipient-provisioning-and-rotation.md) did: the ceremony protocol, retained
outcome and replay rules, lost-response handling and cross-host reuse. Existing browser cases in
`tests/e2e/settings.spec.ts` (`changing the email…`, `changing the master password…`,
`regenerating the Secret Key…`, `the security tab reports the Recovery Key…`) are the acceptance
baseline.
