# 107 — Removing a member rotates the Vault key in Core

Status: ready-for-agent
Blocked by: none

Invitations, Add Member and leaving a Team already run in Core. Removing a member from a Vault or a
Team still runs in TypeScript and fails after a Runtime sign-in.

- Let `prepare_rotation` in `runtime/rotation.rs` accept `VaultMemberRemoval` and `TeamMemberRemoval`,
  reusing the path Team leave uses.
- Switch `components/teams/member-list.tsx` and `components/vaults/vault-member-list.tsx`.
- Delete `use-vault-key-rotation.ts`, `vault-key-rotation-adapter.ts` and the TypeScript rotation
  service in `packages/core`.

Background: `../recipient-provisioning-and-rotation.md`.

## Done when

`teams.spec.ts` passes, including recipient key verification and both removals. The removed member
can no longer read new data.
