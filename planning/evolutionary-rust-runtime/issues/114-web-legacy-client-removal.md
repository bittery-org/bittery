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

2026-09-25 inventory attachment: output of `node scripts/web-legacy-caller-inventory.mjs` on the
implementation commit (paths relative to the repository root; `auth`/`public` is per site,
`wiring` is the retained `ApiProvider` client). Every authenticated caller is owned by 107, 115,
116, 117, 118, 119 or 120; `--check` exits 0.

```text
apps/web/src/components/settings/change-email-dialog.tsx → 115
    auth   useApiClient() as api: auth.changeEmail
    auth   apiQueries.auth.me
    auth   apiQueries.vaults.list
    used by apps/web/src/routes/_app/settings/index.tsx
apps/web/src/components/settings/change-password-dialog.tsx → 115
    auth   useApiClient() as api: auth.changePassword
    auth   apiQueries.auth.me
    auth   apiQueries.vaults.list
    used by apps/web/src/routes/_app/settings/index.tsx
apps/web/src/components/settings/regenerate-recovery-key-dialog.tsx → 115
    auth   useApiClient() as api: auth.storeRecoveryKey
    auth   apiQueries.auth.me
    used by apps/web/src/routes/_app/settings/index.tsx
apps/web/src/components/settings/regenerate-secret-key-dialog.tsx → 115
    auth   useApiClient() as api: auth.regenerateSecretKey
    auth   apiQueries.auth.me
    auth   apiQueries.vaults.list
    used by apps/web/src/routes/_app/settings/index.tsx
apps/web/src/components/settings/setup-recovery-key-dialog.tsx → 115
    auth   useApiClient() as api: auth.storeRecoveryKey
    auth   apiQueries.auth.me
    used by apps/web/src/routes/_app/settings/index.tsx
apps/web/src/components/sign-in-form.tsx → public
    public createApiClientForServer() as ceremonyApiClient: auth.checkEmail, auth.registrationStatus
    used by apps/web/src/routes/_auth/invite.$token.tsx, apps/web/src/routes/_auth/login.tsx
apps/web/src/components/teams/team-settings.tsx → 117
    auth   via useTeamAvatar (@bittery/core/hooks) → packages/core/src/hooks/team/use-team-avatar.ts: useApiClient() as apiClient: teams.createImageUpload, teams.update
    used by apps/web/src/routes/_app/team/index.tsx
apps/web/src/hooks/use-signup-form.ts → 116
    auth   useApiClient() as apiClient: billing.checkout
    public createApiClientForServer() as ceremonyApiClient: auth.registrationStatus, auth.requestSignupVerification, auth.signUp, auth.verifySignupVerification, teams.invitations.public
    auth   via storeLoginSessionOwned (@bittery/core/services/auth-service) → packages/core/src/services/auth-service.ts: createAccountApiClient()
    used by apps/web/src/components/self-hosted-sign-up-form.tsx, apps/web/src/components/sign-up-form.tsx
apps/web/src/hooks/use-vault-key-rotation.ts → 107
    auth   useApiClient() as api: teams.current, teams.members.list
    auth   AccountResolver.resolveAccounts (stored legacy token)
    used by apps/web/src/components/teams/member-list.tsx, apps/web/src/components/vaults/vault-member-list.tsx
apps/web/src/lib/recovery-session.ts → 116
    auth   createAccountApiClient() as apiClient: auth.me, vaults.list
    used by apps/web/src/routes/_auth/recover.tsx
apps/web/src/lib/vault-key-rotation-adapter.ts → 107
    auth   ApiClient parameter as api: teams.finalizeLeaveRotation, teams.members.finalizeRemovalRotation, teams.members.startRemovalRotation, teams.startLeaveRotation, vaultKeyRotation.abandon, vaultKeyRotation.preparationPage, vaultKeyRotation.stage, vaults.members.finalizeRemovalRotation, vaults.members.startRemovalRotation
    used by apps/web/src/hooks/use-vault-key-rotation.ts
apps/web/src/providers/account-runtime-provider.tsx → 120
    auth   via ClientRuntime (@bittery/core/services/client-runtime) → packages/core/src/services/account-session-manager.ts: createStoredAccountApiClient() as client
    used by apps/web/src/components/layout/sidebar.tsx, apps/web/src/components/settings/delete-account-dialog.tsx, apps/web/src/components/sign-in-form.tsx, apps/web/src/hooks/use-signup-form.ts, apps/web/src/providers/platform-provider.tsx, apps/web/src/router.tsx, apps/web/src/routes/_auth/recover.tsx
apps/web/src/router.tsx → wiring
    auth   createSessionRefreshingApiClient() as apiClient
apps/web/src/routes/_app/team/index.tsx → public
    public useApiClient() as api
    public apiQueries.auth.registrationStatus
apps/web/src/routes/_app/vaults/$vaultId/index.tsx → 118
    auth   via useConvertVaultType (@bittery/core/hooks) → packages/core/src/hooks/vault/use-convert-vault-type.ts: VaultService.convertVaultType (stored legacy token)
    auth   via useConvertVaultType (@bittery/core/hooks) → packages/core/src/hooks/vault/mutation-utils.ts: VaultService.refreshVaultKeys (stored legacy token)
apps/web/src/routes/_app/vaults/route.tsx → 118
    auth   via useDeleteVault (@bittery/core/hooks) → packages/core/src/hooks/vault/use-delete-vault.ts: VaultService.deleteVault (stored legacy token)
    auth   via useDeleteVault (@bittery/core/hooks) → packages/core/src/hooks/vault/mutation-utils.ts: VaultService.refreshVaultKeys (stored legacy token)
    auth   via useUpdateVault (@bittery/core/hooks) → packages/core/src/hooks/vault/use-update-vault.ts: VaultService.updateVault (stored legacy token)
    auth   via useUpdateVault (@bittery/core/hooks) → packages/core/src/hooks/vault/mutation-utils.ts: VaultService.refreshVaultKeys (stored legacy token)
apps/web/src/routes/_auth/invite.$token.tsx → 119
    auth   useApiClient() as api: teams.invitations.acceptPublic, teams.invitations.declinePublic, teams.invitations.public
apps/web/src/routes/_auth/recover.tsx → 116
    public createApiClientForServer() as ceremonyApiClient: auth.recoveryData, auth.requestRecoveryVerification, auth.resetPassword, auth.verifyRecovery
    auth   via storeLoginSessionOwned (@bittery/core/services/auth-service) → packages/core/src/services/auth-service.ts: createAccountApiClient()
apps/web/src/routes/share.$token.tsx → public
    public useApiClient() as api: share.access, share.emailAccess, share.verifyEmail
    public apiQueries.shares.public
```

2026-09-25 implementation integrated on `web-residual/integration` after independent static review
(two rounds). `scripts/web-legacy-caller-inventory.mjs` is the executable inventory; `architecture:check`
runs it with `--check`, which fails on an unowned, misowned or stale owner entry (including an owned
file left with public sites only). Zero-caller `apiQueries`/`apiQueryKeys` entries, the unused router
`api` context and three unused stored-token factories are removed; nothing another host executes was
deleted. Ticket 78 records the remaining owners. The review also found three 115 ceremony dialogs
listing Vaults on mount while closed; they now read only while open, as their `auth.me` read already
did. `node --test scripts/web-legacy-caller-inventory.test.mjs` passes 5/5 and the inventory
`--check` exits 0 (both plain `node`, no build). The no-401 browser spec and full CI still run once on
the integrated `pivot/rust-client-core`; status stays `claimed` until then.
