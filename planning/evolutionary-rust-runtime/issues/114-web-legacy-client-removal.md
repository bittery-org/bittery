# 114 — Remove the legacy client from Web

Status: ready-for-agent
Blocked by: 107, 115, 116, 117, 118, 119, 121, 122, 130

Delete the authenticated `ApiProvider` client, the legacy storage, crypto channel and Account
providers, and the Travel unlock check in `account-runtime-provider.tsx` (Core already checks the
policy on every unlock path). Reduce the caller inventory script to a simple import rule that also
catches legacy storage reads, or drop it if nothing can import the removed modules any more.

## Done when

`apps/web` imports nothing from `packages/core`, `storage` or `sync` that owns Session, keys, cache or
Sync. The complete Web browser suite passes.
