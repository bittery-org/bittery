# 114 — Remove the Web legacy authenticated client

Type: task
Status: ready-for-agent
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
