# 115 — Password, email, Secret Key and Recovery Key changes in Core

Status: ready-for-agent
Blocked by: none

Five settings dialogs re-wrap keys in TypeScript from legacy storage. Move the work into Core and
reuse the key creation and re-wrapping in `account_keys.rs`, which signup and recovery use.

- Core reads the private key and all Vault keys fresh right before it submits.
- After a lost reply, Core signs in with the new credentials, then with the old ones, to learn which
  are valid.
- A change is refused while a Vault creation is still pending.
- The Server rejects a change that does not cover every owner-wrapped Vault key.
- The person stays signed in on this device after every change. All other Sessions end where they do today.
- Unlock, sign-in and these changes tell a wrong password from a Server that does not answer.

## Done when

The key cases in `settings.spec.ts` and the Recovery Key test in `auth-recovery.spec.ts` pass. A test shows that a Vault created on another device during
the change stays readable.
