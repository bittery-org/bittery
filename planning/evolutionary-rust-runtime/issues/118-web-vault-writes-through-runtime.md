# 118 — Vault edit, delete and conversion through the Runtime

Status: ready-for-agent
Blocked by: none

`UpdateVault` and `DeleteVault` exist in Core. Add the client methods and hooks, plus an online-only
`ConvertVaultType` command; conversion needs no key rotation. Callers: `routes/_app/vaults/route.tsx`
and `vaults/$vaultId/index.tsx`. Also switch the device-setup dialog to Core `DeviceSetup`.

## Done when

`vaults.spec.ts` passes for rename, image, delete and conversion, and device setup shows its QR code.
