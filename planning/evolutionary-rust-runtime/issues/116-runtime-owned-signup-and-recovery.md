# 116 — Signup and recovery in Core

Status: ready-for-agent
Blocked by: none

Both still create keys in TypeScript, and the Runtime never learns about the new Account, so people
have to sign in again after signing up.

- Core creates the keys, returns the Secret Key and Recovery Key once for the Emergency Kit, registers
  or recovers, and installs the Account.
- Cover plain, invitation and self-hosted signup.
- User id and credentials are created on the client. After a lost reply, Core signs in with them to
  learn whether the Server applied the request.
- Delete `storeLoginSessionOwned`, `recovery-session.ts` and the TypeScript ceremonies once unused.

## Done when

`auth-signup`, `smoke` and `auth-recovery` pass, except the Recovery Key test in Settings, which belongs to 115.
Signup and recovery end in an unlocked Runtime Account.
