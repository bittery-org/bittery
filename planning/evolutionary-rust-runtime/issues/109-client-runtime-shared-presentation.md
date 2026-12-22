# 109 — Runtime presentation lives in client-runtime

Status: claimed
Blocked by: none

The code is in place: `@bittery/client-runtime/presentation` and `/react` replace the former `@bittery/ui` export.

## Done when

`pnpm check:ci` and `pnpm check:ci:rust` pass, and the browser specs for this area pass without a 401.
