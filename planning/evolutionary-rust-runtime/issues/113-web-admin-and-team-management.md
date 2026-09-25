# 113 — Web Admin and Team management through the Runtime

Type: task
Status: claimed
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

## Comments

2026-09-25 handoff (session paused): implementation is committed on branch
`worktree-agent-abbc3e8602f03b9ab` at `a47a01ca` (based on `b14b05c6`, before 111 landed); its
independent review was in progress and is not recorded. Next: review, then rebase onto
`web-residual/integration` (111's registry entries will conflict in protocol.rs, runtime.rs,
bindings, client/index.ts and the React/presentation indexes), integrate, then 114. It added an
optional `member_user_id` to `ReadTeamAdmin` for per-member access; review must confirm that closed
extension. No check has been run.

2026-09-25 implementation integrated on `web-residual/integration` after independent static review
(two rounds, rebased onto 111). `ReadTeamAdmin { account_id }` stays as specified; per-member
access is a separate closed `ReadTeamMemberAccess { account_id, user_id }` so a member click does not
re-read the whole Team. `ReadAuditLog` walks bounded Server cursors in Core with typed, validated
filters. `UpdateTeam`, `DeleteTeam` and `UpdateVaultMemberRole` are online-only commands with no
Replica write. Shared Core de-duplication: one success-command transport and
`ForegroundServerFlow::send_with_one_renewal` now serve 111, 112 and 113 (a held failed billing
redirect is now fenced like every other command); one `useRuntimeServerCommand` hook serves the Web
commands. Found for 114: the Team avatar upload/remove in `team-settings.tsx` (`useTeamAvatar`,
`image-uploads`) still uses the legacy client. No check has been run yet; status stays `claimed`
until the integrated checks pass.
