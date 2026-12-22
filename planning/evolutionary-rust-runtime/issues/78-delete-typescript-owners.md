# 78 — Delete the TypeScript owners

Status: ready-for-agent
Blocked by: 76, 127

Delete what is left of `packages/core`, `storage`, `sync` and `crypto/port`, and the authenticated
client parts of `packages/shared`. Move pure helpers that are still used, such as password analysis
and search, first.

## Done when

No package owns Session, keys, cache or Sync outside Core. Both CI commands pass.
