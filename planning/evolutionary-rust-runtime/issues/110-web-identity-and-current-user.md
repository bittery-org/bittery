# 110 — Web identity from local data

Status: claimed
Blocked by: none

The code is in place: Name, email and Secret Key hint come from the Account status and render offline. `ReadCurrentUser` supplies only role and Recovery Key status.

## Done when

`pnpm check:ci` and `pnpm check:ci:rust` pass, and the browser specs for this area pass without a 401.
