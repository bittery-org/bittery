# 118 — Web Vault writes and conversion through the Runtime

Type: task
Status: needs-triage
Blocked by: 114
Spec: ../web-residual-runtime.md

## Contract

Vault rename, image and delete in `apps/web/src/routes/_app/vaults/route.tsx`
(`useUpdateVault`/`useDeleteVault`) and shared/personal conversion in
`apps/web/src/routes/_app/vaults/$vaultId/index.tsx` (`useConvertVaultType`) still run through the
legacy `VaultService` and its stored-token client. After Runtime Sign-in there is no legacy token, so
they throw "No authenticated API client" without reaching the Server. Move them onto the durable
Runtime Vault commands delivered as capability by [70](70-runtime-vault-update-and-delete.md), with
the conversion gap recorded in `desktop-extension/runtime-inventory.md` ("Web conversion follow-up,
2026-09-09").

## Before ready-for-agent

Map each Web gesture to the existing Runtime command and outcome, confirm whether conversion needs
Key rotation or recipient provisioning (then it belongs with
[107](107-runtime-recipient-provisioning-and-rotation.md)), and name the browser acceptance cases.

## Comments

2026-09-25 opened from 114's executable caller inventory; the maintainer chose follow-up tickets.
