# Finish Web: residual authenticated callers through the Client Runtime

## Frontier resolution

Question: how do the Web callers still on the legacy `createSessionRefreshingApiClient` work after
Runtime Sign-in, which no longer populates the legacy token store (d9e82992), without exporting the
Session or restoring a legacy credential owner?

Answer, resolved with the maintainer on 2026-09-25 in [108](issues/108-web-residual-authenticated-callers.md):
every residual caller moves behind closed, Account-scoped Runtime requests, as
[105](issues/105-web-team-recipient-runtime-operations.md) did for the Team page. Shared
presentation moves into `@bittery/client-runtime` so Desktop, Extension and Mobile reuse it and gain
the same offline behaviour. Key-material ceremonies and Signup/Recovery are separate slices.

## Decisions

1. **Shared presentation lives in `@bittery/client-runtime`.** Pure derivations move to a new
   `@bittery/client-runtime/presentation` export with no React dependency. Composed hooks move to
   the existing `@bittery/client-runtime/react`. `@bittery/ui/runtime-presentation` is deleted and
   `ui` keeps visual components only. `VaultOption` moves to `client-runtime` and `ui` imports it
   from there. The item-payload types the presentation needs (`DecryptedItemData` and its field types) move
   into the leaf `@bittery/types`, which `@bittery/shared` re-exports; `client-runtime` depends on
   `@bittery/types` and `@bittery/api-contract`, never on `shared` (amended 2026-09-25, see 109:
   `shared` → `crypto-port` → `client-runtime` already exists, so a `shared` edge would close a
   cycle turbo rejects). Any hook or derivation that turns Runtime data into
   UI state belongs there; apps render and route only.
2. **Local data first.** Dashboard Vaults and stats derive from the Runtime Replica
   (`useRuntimeItemsView`), not `GET /api/v1/vaults` or `/api/v1/vault-stats`. Vault and non-deleted
   Item counts use a pure `deriveDashboardStats`. Identity (name, email, Team name and avatar, Secret
   Key hint) comes from `AccountStatus.display_identity`, which the Runtime already publishes. Both
   work offline.
3. **Per-resource closed reads.** Add `ReadCurrentUser`, `ReadDeviceSessions`, `ReadEntitlements`,
   `ReadBillingStatus`, `ReadAttachmentUsage`, `ReadTeamAdmin` and `ReadAuditLog`. Each takes an
   Account and caller lifetime only, never a URL, method, header, body or credential. Core reuses
   the existing `AuthHttpClient` routes and 105's typed problem mapping, bounded pagination and
   Account/lock/cancellation fences. `ReadTeamPage` is unchanged. Each read has one hook in
   `client-runtime/react`, shared by every caller of that resource.
4. **Offline policy.** Server-only reads are online-only and show an explicit offline-unavailable
   state, distinct from failed and absent. Unavailable entitlements make the gated feature
   unavailable, never wrongly allowed or denied. Last-known entitlement caching is deferred to the
   later offline-support effort.
5. **Billing redirects.** `StartBillingCheckout { account_id, plan }` and
   `OpenBillingPortal { account_id }` return a typed `{ url }` or a typed problem. Core accepts only
   an absolute `https` URL and applies no provider-domain allowlist. The host performs the top-level
   navigation. The `?checkout=success` return invalidates the billing read hooks.
6. **Simple mutations.** `RenameDeviceSession`, `RevokeDeviceSession`, `UpdateTeam`, `DeleteTeam`
   and `UpdateVaultMemberRole` follow the existing closed-mutation pattern
   (`MyInvitationMutationAnswer`). They are online-only foreground commands, never queued; offline
   returns a typed connection-required outcome. Core refuses to revoke the current Session;
   `SignOut` stays its only path. Renaming the current Session remains allowed. After success the
   host invalidates affected reads; access changes reach the Replica through normal Sync, never a
   hand-written local write.
7. **Out of scope here.** Key-material ceremonies go to
   [115](issues/115-runtime-key-material-ceremonies.md). Signup and Recovery, including Signup's
   checkout, go to [116](issues/116-runtime-owned-signup-and-recovery.md). Public callers stay on the
   public client. [107](issues/107-runtime-recipient-provisioning-and-rotation.md) keeps
   `InviteDialog`, `AddMemberDialog` and `useVaultKeyRotation`. Team avatar upload and removal go to
   [117](issues/117-runtime-team-avatar.md) (added 2026-09-25, found by 114's inventory). Web Vault writes and
   conversion go to [118](issues/118-web-vault-writes-through-runtime.md), invite-link accept/decline to
   [119](issues/119-runtime-invitation-link-response.md) and the Travel unlock-policy check to
   [120](issues/120-runtime-travel-unlock-policy-check.md) (added 2026-09-25 from the same inventory). Same-profile cross-tab Session
   arbitration stays with [78](issues/78-cross-host-runtime-cleanup-and-conformance.md).

## Caller inventory

Observed 2026-09-25 in `apps/web/src`; each task regenerates it executably before starting.

| Resource | Callers | Ticket |
|---|---|---|
| Identity / `auth.me` | sidebar, home, settings index, device-setup, import onboarding, admin, billing (ceremony dialogs go to 115) | 110 |
| `vaults.list`, `vaults.stats` | dashboard vaults-card, stat-strip (ceremony dialogs go to 115) | 111 |
| `auth.sessions`, rename, revoke | dashboard devices-card, stat-strip, settings device-management | 111 |
| `billing.entitlements`, status, attachment usage, checkout, portal | sidebar, route guard, runtime item attachments, admin, billing | 112 |
| `teams.current`, members, member access, `audit.list`, `teams.update`, `teams.remove`, `vaults.members.updateRole` | admin, team settings, delete-team dialog, vault member list | 113 |

## Acceptance

Each task starts from an actual Runtime Sign-in browser regression that fails today with 401 and
passes afterwards with no legacy auth token and no 401 from a signed-in page. Core tests cover exact
routes, typed problems, pagination where applicable, offline-unavailable outcomes and held-response
Account/lock/cancellation fences. Regenerate contracts under ADR 0012, run affected types and tests,
independent review and simplification, then `pnpm check:ci` and `pnpm check:ci:rust` before closure.
No Server route or cryptographic-format change is required.
