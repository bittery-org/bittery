# 114 — Remove the Web legacy authenticated client

Type: task
Status: claimed
Blocked by: 110, 111, 112, 113
Spec: ../web-residual-runtime.md

## Contract

Regenerate the executable Web caller inventory. Every remaining authenticated legacy caller must
belong to 107, 115 or 116; there must be no other. Remove the `apiQueries` entries and legacy
client wiring that now have zero executable callers. Keep what 107, 115 and 116 still need, and
keep public callers on the public client. Record the remaining owners on
[78](78-cross-host-runtime-cleanup-and-conformance.md)'s inventory. Do not delete shared modules
another host still executes.

## Acceptance

Inventory output is attached to this ticket and lists only 107/115/116 owners. A signed-in browser
session across Dashboard, Settings, Devices, Billing, Admin and Team produces no 401. Then
`pnpm check:ci` and `pnpm check:ci:rust`.

## Comments

2026-09-25 maintainer decision: the regenerated inventory found Team avatar upload/removal
(`useTeamAvatar`) outside 107, 115 and 116. It is owned by the new
[117](117-runtime-team-avatar.md), so this ticket's remaining owners are 107, 115, 116 and 117.

2026-09-25 maintainer decision: the inventory's four remaining unowned callers get follow-up
tickets: Vault rename/image/delete and conversion → [118](118-web-vault-writes-through-runtime.md),
invite-link accept/decline (401 today) → [119](119-runtime-invitation-link-response.md), and the
Travel unlock-policy check → [120](120-runtime-travel-unlock-policy-check.md). Remaining owners are
107, 115, 116, 117, 118, 119 and 120.
