# 107 — Remove members and replace the Vault key

Status: ready-for-agent
Blocked by: step 2 of 124

[ADR 0013](../../../docs/adr/0013-rotation-plans-coordinate-vault-key-rotation.md) describes the design.
Step 2 of 124 brings the Server side and leaving a Team. This ticket adds what owners and admins do.

- One Core command, "replace the key of this Vault": create the plan, seal again, finalize. It starts over
  at most three times when the plan is stale. Every other member's key must be verified, as when sharing.
- Removing a member from a Vault or a Team is one request. Core then replaces the key of every affected
  Vault the person manages.
- A Vault that is due for a new key says so to its owners and admins, with one button.
- Switch `components/teams/member-list.tsx` and `components/vaults/vault-member-list.tsx`. Delete
  `use-vault-key-rotation.ts`, `vault-key-rotation-adapter.ts` and the TypeScript rotation service in
  `packages/core`.

## Done when

`teams.spec.ts` passes, including recipient key verification and both removals. A removed member loses
access at once, even if replacing the key fails, and cannot read data written under the new key.
