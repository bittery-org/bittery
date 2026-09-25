# 113 — Web Admin and Team management through the Runtime

Type: task
Status: ready-for-agent
Blocked by: 109, 110
Spec: ../web-residual-runtime.md

## Contract

- Add closed `ReadTeamAdmin { account_id }` covering `routes/_app/admin/index.tsx`'s current Team,
  members and member-access reads. Reuse `ReadTeamPage`'s internal routes; do not duplicate them.
- Add closed `ReadAuditLog` with Core-owned bounded pagination and the admin page's filters.
- Add `UpdateTeam`, `DeleteTeam` (`components/teams/team-settings.tsx`,
  `delete-team-dialog.tsx`) and `UpdateVaultMemberRole` (`components/vaults/vault-member-list.tsx`)
  on the closed-mutation pattern. They are online-only and never queued. After success the host
  invalidates affected reads; lost access arrives through Sync, never a local write.
- `use-vault-key-rotation.ts` (`teams.members.list`) stays with 107.

## Acceptance

RED first: the Admin page fails with 401 after Runtime Sign-in. GREEN:
`tests/e2e/admin.spec.ts` → `the Activity tab lists audit events, filters them, and opens one in
detail` and `the People tab profiles a member, and that member is redirected off /admin` pass with no
401. A Team rename, a Team delete and a Vault member role change each succeed in the browser, and
the Replica reflects the access change after Sync. Core tests cover pagination, typed problems,
connection-required outcomes and fences. Then the spec's full checks.
