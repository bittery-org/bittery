# 118 — Vault edit, delete and conversion through the Runtime

Status: ready-for-agent
Blocked by: none

`UpdateVault` and `DeleteVault` exist in Core. Add the client methods and hooks, plus an online-only
`ConvertVaultType` command; conversion needs no key rotation. Callers: `routes/_app/vaults/route.tsx`
and `vaults/$vaultId/index.tsx`.

Hide "Set up another device" on Web and Desktop: no app reads its QR code until 128 brings it back.

## Done when

`vaults.spec.ts` passes for rename, image, delete and conversion.
