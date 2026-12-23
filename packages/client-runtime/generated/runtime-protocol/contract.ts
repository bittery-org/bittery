/* eslint-disable */
/* This file is generated. Do not edit. */

export type ObservationRequest = ({
accountId: string
type: "vaultExport"
vaultIds: string[]
} | {
accountId: string
type: "travelMode"
} | {
type: "writableVaultCatalog"
} | {
accountId: string
type: "items"
} | {
accountId: string
type: "operations"
} | {
accountId: (string | null)
type: "runtimeStatus"
})
/**
 * Nonplaintext terminal controls bypass revoked plaintext delivery tokens.
 */
export type ObservationControl = {
reason: VaultExportRetirementReason
type: "vaultExportRetired"
}
export type VaultExportRetirementReason = ("scopeRetired" | "runtimeClosed" | "connectionClosed")
/**
 * The declared envelope every external Runtime request answers with.
 *
 * Serde would otherwise emit its externally tagged `Result` spelling, an implicit wire shape no
 * contract describes. This adjacent tagging matches `RuntimeProjection`, and it keeps the
 * success payload intact: `RuntimeResponse` is itself internally tagged on `type`, so an
 * internally tagged envelope would collide with it.
 */
export type RuntimeOutcome = ({
type: "succeeded"
value: RuntimeResponse
} | {
type: "failed"
value: RuntimeError
})
export type RuntimeResponse = ({
members: AvailableVaultMember[]
type: "availableVaultMembers"
} | {
members: CurrentVaultMember[]
type: "vaultMembers"
} | {
type: "vaultMemberAdded"
userId: string
vaultId: string
} | {
currentRole: (VaultRole | null)
type: "vaultMemberAddUncertain"
userId: string
vaultId: string
} | {
teamId: string
type: "teamLeft"
} | {
type: "memberRemoved"
vaultIdsDue: string[]
vaultsDueForOthers: number
} | {
type: "vaultKeyReplaced"
vaultId: string
} | {
accountId: string
type: "vaultKeyConfirmed"
vaultId: string
} | {
members: UnverifiedVaultMember[]
type: "vaultKeyNeedsVerification"
vaultId: string
} | {
count: number
type: "vaultKeyLeavesUnreadable"
vaultId: string
} | {
invitations: MyTeamInvitation[]
type: "myTeamInvitations"
} | {
teamId: string
teamName: string
type: "myTeamInvitationAccepted"
} | {
teamId: string
teamName: string
type: "myTeamInvitationAcceptRefreshRequired"
} | {
type: "myTeamInvitationDeclined"
} | {
action: MyInvitationAction
currentTeamId: (string | null)
invitationId: string
pending: (boolean | null)
type: "myTeamInvitationUncertain"
} | {
composer: InvitationComposerData
type: "invitationComposer"
} | {
candidate: (InvitationCandidate | null)
continuationId: (string | null)
invitationId: string
token: string
type: "teamInvitationCreated"
} | {
invitationId: string
token: string
type: "teamInvitationProvisioned"
} | {
invitationId: string
type: "teamInvitationProvisioningNotRequired"
} | {
originalInvitationId: (string | null)
phase: InvitationUncertainPhase
type: "teamInvitationUncertain"
} | {
type: "invitationContinuationReleased"
} | {
invitationId: string
type: "teamInvitationCancelled"
} | {
invitationId: string
token: string
type: "teamInvitationResent"
} | {
action: InvitationAdminAction
invitationId: string
pending: (boolean | null)
type: "teamInvitationAdminUncertain"
} | {
page: TeamPageData
type: "teamPage"
} | {
type: "currentUser"
user: CurrentUserData
} | {
entitlements: BillingEntitlementsData
type: "billingEntitlements"
} | {
status: BillingStatusData
type: "billingStatus"
} | {
type: "attachmentUsage"
usage: AttachmentUsageData
} | {
type: "billingRedirect"
url: string
} | {
sessions: DeviceSession[]
type: "deviceSessions"
} | {
deviceName: string
sessionId: string
type: "deviceSessionRenamed"
} | {
sessionId: string
type: "deviceSessionRevoked"
} | {
sessionId: string
type: "currentDeviceSessionRevokeRefused"
} | {
admin: TeamAdminData
type: "teamAdmin"
} | {
access: TeamMemberAccess
type: "teamMemberAccess"
} | {
log: AuditLogData
type: "auditLog"
} | {
teamId: string
type: "teamUpdated"
} | {
type: "vaultChanged"
vaultId: string
} | {
teamId: string
type: "teamDeleted"
} | {
role: VaultRole
type: "vaultMemberRoleUpdated"
userId: string
vaultId: string
} | {
scope: string
type: "recipientKeyScope"
} | {
fingerprint: string
type: "ownKeyFingerprint"
userId: string
} | {
type: "recipientKeyVerified"
} | {
publicKey: string
type: "verifiedRecipientKey"
} | {
accountId: string
result: TravelModeCommandResult
type: "travelMode"
} | {
type: "activityRecorded"
} | {
type: "networkReturnNoted"
} | {
/**
 * This Runtime was busy with an Account that has newer data. Ask again soon.
 */
behind: boolean
/**
 * An Account was added, replaced, signed out or removed elsewhere. This Runtime no longer
 * holds its keys, and only a new one can show what is stored now.
 */
restartRequired: boolean
type: "deviceRechecked"
} | {
accountId: string
inactivityTimeoutMs: string
masterPasswordReentryPeriodMs: string
type: "localSecuritySettings"
} | {
disclosure: DeviceSetupDisclosure
type: "deviceSetup"
} | {
accounts: AccountUnlockResult[]
type: "accountsUnlocked"
} | {
accounts: BiometricAccountAvailability[]
hardware: BiometricHardware
masterPasswordReentryPeriodMs: string
type: "biometricAvailability"
} | {
accountId: string
enabled: boolean
type: "biometricEnabled"
} | {
accounts: BiometricAccountUnlock[]
type: "biometricUnlock"
} | {
periodMs: string
type: "masterPasswordReentryPeriod"
} | {
accounts: LocalDataAccount[]
type: "localData"
} | {
type: "localDataReset"
} | {
accountId: string
type: "lostChangesAcknowledged"
} | {
accountId: string
operationId: string
type: "unsavedChangeDismissed"
} | {
accountId: string
type: "signedIn"
userId: string
} | {
recoveryKey: string
secretKey: string
type: "signupPrepared"
} | {
accountId: (string | null)
type: "signupCompleted"
} | {
accepted: boolean
type: "recoveryCodeChecked"
} | {
type: "recoveryKeyRejected"
} | {
accountId: (string | null)
secretKey: string
type: "accountRecovered"
} | {
type: "accountSetupDiscarded"
} | {
key: string
type: "accountKeyPrepared"
} | {
type: "credentialsChanged"
unlocked: boolean
} | {
access: AccountAccessState
accountId: string
type: "accessChanged"
} | {
outcome: AccountDeletionOutcome
type: "accountDeletion"
} | {
operationId: string
replicaRevision: string
type: "vaultDeletionAccepted"
vaultId: string
} | {
operationId: string
replicaRevision: string
type: "vaultUpdateAccepted"
vaultId: string
} | {
operationId: string
replicaRevision: string
type: "vaultCreationAccepted"
vaultId: string
} | {
itemId: string
operationId: string
replicaRevision: string
type: "accepted"
} | {
itemIds: string[]
operationId: string
replicaRevision: string
type: "importBatchAccepted"
vaultId: string
} | {
accountId: string
itemId: string
link: CreatedShareLink
type: "shareLinkCreated"
} | {
reason: ShareRefusal
type: "shareLinkRefused"
} | {
accountId: string
baseShareUrl: string
itemId: string
links: ShareLinkSummary[]
type: "itemShareLinks"
} | {
accountId: string
linkId: string
logs: ShareAccessLog[]
type: "shareAccessLogs"
} | {
accountId: string
linkId: string
type: "shareLinkRevoked"
} | {
accountId: string
attachmentId: string
type: "attachmentRenamed"
} | {
accountId: string
attachmentId: string
type: "attachmentDeleted"
} | {
accountId: string
attachmentId: string
type: "attachmentDownloaded"
} | {
attachmentId: string
replicaRevision: string
type: "attachmentUploaded"
} | {
/**
 * @maxItems 4
 */
failures?: []|[TeardownPhase]|[TeardownPhase, TeardownPhase]|[TeardownPhase, TeardownPhase, TeardownPhase]|[TeardownPhase, TeardownPhase, TeardownPhase, TeardownPhase]
scope: TeardownScope
status: TeardownStatus
type: "teardown"
})
export type VaultRole = ("owner" | "admin" | "member" | "read-only")
export type TeamRole = ("owner" | "admin" | "member")
export type MyInvitationAction = ("accept" | "decline")
export type InvitationUncertainPhase = ("firstSend" | "cancelOriginal" | "replacementSend")
export type InvitationAdminAction = ("cancel" | "resend")
export type TeamPageRole = ("owner" | "admin" | "member")
export type InvitationStatus = ("pending" | "accepted" | "declined" | "expired")
export type BillingDeploymentMode = ("cloud" | "self-hosted")
export type BillingPlanId = ("free" | "personal" | "family" | "team")
export type BillingSubscriptionStatus = ("none" | "incomplete" | "trialing" | "active" | "past_due" | "canceled" | "unpaid")
export type TeamMemberShareLinkStatus = ("active" | "expired" | "exhausted" | "revoked")
export type AuditActionGroup = ("auth" | "team" | "vault" | "item" | "share" | "other")
export type AuditEventResult = ("success" | "failure")
export type AuditEventSource = ("audit_log" | "share_access_log")
export type TravelModeCommandResult = ({
enforcement: TravelModeEnforcement
policy: TravelModePolicy
type: "confirmed"
} | {
policy: TravelModePolicy
type: "retryRequired"
} | {
lastVerifiedPolicy: (TravelModePolicy | null)
type: "uncertain"
})
export type TravelModeEnforcement = ("unverified" | "ready" | "refreshing")
export type RuntimeErrorCode = (("RECIPIENT_KEY_UNVERIFIED" | "RECIPIENT_KEY_CHANGED" | "RECIPIENT_FINGERPRINT_MISMATCH" | "RUNTIME_CLOSED" | "CANCELLED" | "ACCOUNT_MISSING" | "ACCOUNT_ALREADY_INSTALLED" | "AUTHENTICATION_REQUIRED" | "AUTHENTICATION_UNAVAILABLE" | "CREDENTIAL_UNAVAILABLE" | "STORAGE_UNAVAILABLE" | "RETRYABLE_TRANSPORT" | "VERSION_EVIDENCE_UNAVAILABLE" | "AUTHORITY_MISSING" | "ACCESS_DENIED" | "READ_ONLY" | "QUOTA_EXCEEDED" | "SIZE_REJECTED" | "SOURCE_FAILURE" | "SINK_FAILURE" | "INVARIANT_VIOLATION") | "CREDENTIALS_REJECTED" | "ACCOUNT_DELETED" | "NOT_APPLIED" | "OUTCOME_UNKNOWN" | "CONNECTION_REQUIRED" | "VAULT_KEY_SUPERSEDED" | "VAULT_KEY_UNCONFIRMED")
export type BiometricFailure = ("unavailable" | "notEnrolled" | "notEnabled" | "passwordRequired" | "cancelled" | "failed" | "lockedOut" | "accountChanged" | "travelUnverified" | "storageUnavailable")
export type BiometricKind = ("touchId" | "faceId" | "windowsHello" | "fingerprint" | "face" | "other")
export type AccountAccessState = ("signedOut" | "locked" | "unlocked")
export type AccountDeletionOutcome = ({
/**
 * @maxItems 4
 */
failures?: []|[TeardownPhase]|[TeardownPhase, TeardownPhase]|[TeardownPhase, TeardownPhase, TeardownPhase]|[TeardownPhase, TeardownPhase, TeardownPhase, TeardownPhase]
type: "deleted"
} | {
type: "confirmationEmailMismatch"
} | {
type: "blocked"
})
/**
 * Closed, bounded failure vocabulary. It deliberately carries no host detail or identity.
 */
export type TeardownPhase = ("hostCleanup" | "platformStorage" | "replica")
export type ShareRefusal = ("itemMissing" | "readOnly" | "notInPlan" | "limitReached")
export type ShareAccessMode = ("anyone" | "email-restricted")
export type ShareLinkStatus = ("active" | "expired" | "exhausted" | "revoked")
export type TeardownScope = ({
accountId: string
type: "account"
} | {
type: "device"
})
export type TeardownStatus = ("complete" | "incomplete")
export type ErrorCode = ("INTERNAL_ERROR" | "BAD_REQUEST" | "NOT_FOUND" | "FORBIDDEN" | "UNAUTHORIZED" | "CONFLICT" | "RATE_LIMITED" | "PAYLOAD_TOO_LARGE" | "INVALID_REQUEST" | "UNSUPPORTED_MEDIA_TYPE" | "PRECONDITION_REQUIRED" | "VERSION_CONFLICT" | "API_ROUTE_NOT_FOUND" | "METHOD_NOT_ALLOWED" | "SERVICE_UNAVAILABLE" | "INVALID_QUERY" | "INVALID_PAGE_LIMIT" | "INVALID_LIMIT" | "INVALID_CURSOR" | "INVALID_IF_MATCH" | "INVALID_VERSION" | "INVALID_ITEM_STATE" | "INVALID_EMAIL" | "ACCOUNT_DELETION_CONFIRMATION_MISMATCH" | "ACCOUNT_DELETION_BLOCKED" | "FIELD_CANNOT_BE_CLEARED" | "SEARCH_TOO_LONG" | "TOO_MANY_HIDDEN_VAULTS" | "INVALID_IDEMPOTENCY_KEY" | "IDEMPOTENCY_NOT_ALLOWED" | "INVALID_OPERATION_ID" | "OPERATION_ID_REUSED" | "OPERATION_OUTCOME_NOT_FOUND" | "ATTACHMENT_QUOTA_EXCEEDED" | "VAULT_KEY_SUPERSEDED" | "RECENT_SIGN_IN_REQUIRED")
export type RuntimeProjection = ({
type: "vaultExport"
value: VaultExportProjection
} | {
type: "travelMode"
value: TravelModeProjection
} | {
type: "writableVaultCatalog"
value: WritableVaultCatalogProjection
} | {
type: "items"
value: ItemsProjection
} | {
type: "operations"
value: OperationsProjection
} | {
type: "runtimeStatus"
value: RuntimeStatusProjection
})
export type ItemDraft = ({
category: "login"
data: LoginItemData
} | {
category: "secure-note"
data: SecureNoteItemData
} | {
category: "credit-card"
data: CreditCardItemData
} | {
category: "identity"
data: IdentityItemData
} | {
category: "authenticator"
data: AuthenticatorItemData
})
export type CustomFieldKind = ("text" | "password" | "email" | "url")
export type PasskeyStatus = ("active" | "suspect")
export type PasskeyStatusReason = ("manual" | "unknown-credential" | "signing-error" | "other")
export type TotpAlgorithm = ("SHA1" | "SHA256" | "SHA512")
export type TotpDigits = (6 | 7 | 8)
export type ItemProjectionStatus = ("pending" | "authoritative" | "failed")
export type VaultProjectionType = ("personal" | "team")
/**
 * One Account's membership in one Vault.
 *
 * The values are the Server's own closed `VaultRole` set, spelled the way the Server spells
 * them, so a host that already renders a role does not need a second vocabulary and a
 * translation table between the two.
 */
export type VaultProjectionRole = ("owner" | "admin" | "member" | "read-only")
/**
 * The ordinary Item surface. Credential metadata is visible, but signing material is not.
 */
export type PublicItemDraft = ({
category: "login"
data: PublicLoginItemData
} | {
category: "secure-note"
data: SecureNoteItemData
} | {
category: "credit-card"
data: CreditCardItemData
} | {
category: "identity"
data: IdentityItemData
} | {
category: "authenticator"
data: AuthenticatorItemData
})
export type DuplicateSourceGuard = ({
itemVersion: number
type: "authoritative"
} | {
operationId: string
type: "acceptedOverlay"
})
export type OperationProjectionKind = ("createVault" | "updateVault" | "deleteVault" | "createItem" | "updateItem" | "setItemFavorite" | "trashItem" | "restoreItem" | "moveItem" | "permanentlyDeleteItem" | "importItems")
export type OperationResolution = ("pending" | "applied" | "rejected")
export type AccountWaitingReason = "reauthenticationRequired"
export type RuntimeRequest = ({
accountId: string
type: "listAvailableVaultMembers"
vaultId: string
} | {
accountId: string
type: "listVaultMembers"
vaultId: string
} | {
accountId: string
role: VaultRole
type: "addVaultMember"
userId: string
vaultId: string
} | {
accountId: string
teamId: string
type: "leaveTeam"
} | {
accountId: string
teamId: string
type: "removeTeamMember"
userId: string
} | {
accountId: string
type: "removeVaultMember"
userId: string
vaultId: string
} | {
/**
 * How many entries that do not open the person has agreed to leave behind.
 */
acceptedUnreadable: number
accountId: string
type: "replaceVaultKey"
vaultId: string
} | {
accountId: string
keyId: string
type: "confirmVaultKey"
vaultId: string
} | {
accountId: string
type: "listMyTeamInvitations"
} | {
accountId: string
invitationId: string
type: "acceptMyTeamInvitation"
} | {
accountId: string
invitationId: string
type: "declineMyTeamInvitation"
} | {
accountId: string
teamId: string
type: "readInvitationComposer"
} | {
accountId: string
email: string
role: TeamRole
teamId: string
type: "createTeamInvitation"
} | {
accountId: string
continuationId: string
type: "provisionTeamInvitation"
} | {
accountId: string
continuationId: string
type: "releaseInvitationContinuation"
} | {
accountId: string
invitationId: string
teamId: string
type: "cancelTeamInvitation"
} | {
accountId: string
invitationId: string
teamId: string
type: "resendTeamInvitation"
} | {
accountId: string
type: "readTeamPage"
} | {
accountId: string
type: "readCurrentUser"
} | {
accountId: string
type: "readEntitlements"
} | {
accountId: string
type: "readBillingStatus"
} | {
accountId: string
type: "readAttachmentUsage"
} | {
accountId: string
plan: BillingCheckoutPlan
type: "startBillingCheckout"
} | {
accountId: string
type: "openBillingPortal"
} | {
accountId: string
type: "readDeviceSessions"
} | {
accountId: string
deviceName: string
sessionId: string
type: "renameDeviceSession"
} | {
accountId: string
sessionId: string
type: "revokeDeviceSession"
} | {
accountId: string
type: "readTeamAdmin"
} | {
accountId: string
type: "readTeamMemberAccess"
userId: string
} | {
accountId: string
query: AuditLogQuery
type: "readAuditLog"
} | {
accountId: string
name: string
teamId: string
type: "updateTeam"
} | {
accountId: string
teamId: string
type: "deleteTeam"
} | {
accountId: string
role: VaultRole
type: "updateVaultMemberRole"
userId: string
vaultId: string
} | {
accountId: string
image: string
teamId: string
type: "setTeamImage"
} | {
accountId: string
teamId: string
type: "removeTeamImage"
} | {
accountId: string
image: string
type: "setVaultImage"
vaultId: string
} | {
accountId: string
type: "removeVaultImage"
vaultId: string
} | {
accountId: string
type: "convertVaultType"
vaultId: string
vaultType: CreateVaultType
} | {
accountId: string
type: "recipientKeyScope"
} | {
accountId: string
type: "ownKeyFingerprint"
} | {
accountId: string
expectedFingerprint: string
publicKey: string
recipientUserId: string
scope: string
type: "verifyRecipientKey"
} | {
accountId: string
publicKey: string
recipientUserId: string
scope: string
type: "verifiedRecipientKey"
} | {
accountId: string
masterPassword: string
type: "disableTravelMode"
} | {
accountId: string
hiddenVaultIds: string[]
type: "enableTravelMode"
} | {
accountId: string
hiddenVaultIds: string[]
type: "setTravelModeHiddenVaults"
} | {
accountId: string
type: "refreshTravelMode"
} | {
type: "inspectLocalData"
} | {
type: "resetLocalData"
} | {
accountId: string
type: "acknowledgeLostChanges"
} | {
accountId: string
operationId: string
type: "saveUnsavedChange"
vaultId: string
} | {
accountId: string
operationId: string
type: "dismissUnsavedChange"
} | {
email: string
insecureTransportConfirmed: boolean
masterPassword: string
secretKey: string
serverUrl: string
type: "signIn"
} | {
type: "prepareSignup"
} | {
email: string
insecureTransportConfirmed: boolean
invitationToken: (string | null)
masterPassword: string
name: string
organizationName: (string | null)
plan: (SignupPlan | null)
serverUrl: string
/**
 * Empty on a Server that does not verify the email address.
 */
signupVerificationToken: string
type: "completeSignup"
} | {
code: string
email: string
insecureTransportConfirmed: boolean
serverUrl: string
type: "verifyRecovery"
} | {
newMasterPassword: string
recoveryKey: string
type: "recoverAccount"
} | {
type: "discardAccountSetup"
} | {
accountId: string
currentMasterPassword: string
kind: AccountKeyKind
type: "prepareAccountKey"
} | {
accountId: string
change: CredentialChange
currentMasterPassword: string
type: "changeCredentials"
} | {
accountIds: string[]
type: "biometricAvailability"
} | {
accountId: string
enabled: boolean
type: "setBiometricEnabled"
} | {
accountId: string
promptMessage: string
type: "biometricUnlock"
} | {
accountIds: string[]
promptMessage: string
type: "biometricUnlockAccounts"
} | {
periodMs: string
type: "setMasterPasswordReentryPeriod"
} | {
accountId: string
type: "localSecuritySettings"
} | {
accountId: string
timeoutMs: string
type: "setInactivityTimeout"
} | {
accountId: string
kind: ActivityKind
type: "recordActivity"
} | {
type: "recheckDevice"
} | {
type: "networkReturned"
} | {
accountId: string
type: "deviceSetup"
} | {
accountIds: string[]
masterPassword: string
type: "quickUnlockAccounts"
} | {
accountId: string
masterPassword: string
type: "quickUnlock"
} | {
accountId: string
type: "lock"
} | {
accountId: string
type: "signOut"
} | {
accountId: string
type: "removeAccount"
} | {
accountId: string
confirmEmail: string
masterPassword: string
type: "deleteAccount"
} | {
type: "wipe"
} | {
accountId: string
type: "deleteVault"
vaultId: string
} | {
accountId: string
icon: VaultIconPatch
name: (string | null)
type: "updateVault"
vaultId: string
} | {
accountId: string
icon: string
name: string
type: "createVault"
vaultType: CreateVaultType
} | {
accountId: string
draft: EditableItemDraft
type: "createItem"
vaultId: string
} | {
accountId: string
/**
 * @maxItems 200
 */
items: ImportItemDraft[]
type: "importItems"
vaultId: string
} | {
accountId: string
draft: EditableItemDraft
guard: ItemEditGuard
itemId: string
type: "updateItem"
} | {
accountId: string
credentialId: string
guard: ItemEditGuard
itemId: string
publicKeyFingerprint: string
rpId: string
type: "removePasskey"
} | {
accountId: string
sourceGuard: ItemDuplicateGuard
sourceItemId: string
title: string
type: "duplicateItem"
} | {
accountId: string
favorite: boolean
itemId: string
type: "setItemFavorite"
} | {
accountId: string
itemId: string
type: "trashItem"
} | {
accountId: string
itemId: string
type: "restoreItem"
} | {
accountId: string
itemId: string
targetVaultId: string
type: "moveItem"
} | {
accountId: string
itemId: string
type: "permanentlyDeleteItem"
} | {
accountId: string
draft: CreateShareDraft
itemId: string
type: "createShare"
} | {
accountId: string
itemId: string
type: "listItemShareLinks"
} | {
accountId: string
itemId: string
linkId: string
type: "listShareAccessLogs"
} | {
accountId: string
itemId: string
linkId: string
type: "revokeShareLink"
} | {
accountId: string
attachmentId: string
name: string
type: "renameAttachment"
} | {
accountId: string
attachmentId: string
type: "deleteAttachment"
} | {
accountId: string
attachmentId: string
sinkCapabilityId: string
type: "downloadAttachment"
} | {
accountId: string
contentType: string
fileSize: string
itemId: string
name: string
sourceCapabilityId: string
type: "uploadAttachment"
})
/**
 * The paid plans a checkout may target; the free plan never needs one.
 */
export type BillingCheckoutPlan = ("personal" | "family" | "team")
export type AuditActionGroupFilter = ("all" | "auth" | "team" | "vault" | "item" | "share" | "other")
export type AuditResultFilter = ("all" | "success" | "failure")
export type CreateVaultType = ("personal" | "shared")
/**
 * The plan a cloud signup starts with. The checkout of a paid one follows the signup.
 */
export type SignupPlan = ("free" | "personal" | "family" | "team")
export type AccountKeyKind = ("secretKey" | "recoveryKey")
/**
 * The two keys are the ones that `PrepareAccountKey` created.
 */
export type CredentialChange = ({
newMasterPassword: string
type: "masterPassword"
} | {
newEmail: string
type: "email"
} | {
type: "secretKey"
} | {
type: "recoveryKey"
})
export type ActivityKind = ("interaction" | "focus" | "blur")
export type VaultIconPatch = ({
type: "unchanged"
} | {
type: "clear"
} | {
type: "set"
value: string
})
/**
 * A normal Create or Update cannot submit a credential, even if the caller forges JSON.
 */
export type EditableItemDraft = ({
category: "login"
data: EditableLoginItemData
} | {
category: "secure-note"
data: SecureNoteItemData
} | {
category: "credit-card"
data: CreditCardItemData
} | {
category: "identity"
data: IdentityItemData
} | {
category: "authenticator"
data: AuthenticatorItemData
})
export type ShareExpiration = ("1hour" | "1day" | "7days" | "14days" | "30days")

export interface RuntimeProtocolContract {
observation: ObservationRequest
observation_control: ObservationControl
outcome: RuntimeOutcome
projection: RuntimeProjection
request: RuntimeRequest
}
export interface AvailableVaultMember {
email: string
name: string
publicKey: string
userId: string
}
export interface CurrentVaultMember {
email: string
name: string
role: VaultRole
userId: string
}
/**
 * A Member of the Vault whose key this Account has not verified, or whose key has changed since.
 * The new Vault key is wrapped for nobody before every one of them is verified.
 */
export interface UnverifiedVaultMember {
publicKey: string
userId: string
}
/**
 * Only authenticated pending Invitations addressed to this User are projected.
 */
export interface MyTeamInvitation {
expiresAt: string
id: string
invitedBy: string
role: TeamRole
teamId: string
teamName: string
}
export interface InvitationComposerData {
billingEnabled: boolean
seatPreview: (InvitationSeatPreview | null)
teamId: string
teamPlanActive: boolean
vaults: InvitationComposerVault[]
}
export interface InvitationSeatPreview {
currency: string
currentQuantity: string
estimatedNextPaymentCents: string
lines: InvitationSeatPreviewLine[]
nextQuantity: string
totalLineItemsCents: string
}
export interface InvitationSeatPreviewLine {
amountCents: string
currency: string
description: string
id: string
isProration: boolean
periodEnd: string
periodStart: string
quantity: (string | null)
unitAmountCents: (string | null)
}
export interface InvitationComposerVault {
id: string
name: string
}
export interface InvitationCandidate {
fingerprint: string
publicKey: string
recipientUserId: string
}
export interface TeamPageData {
invitations: TeamPageInvitation[]
members: TeamPageMember[]
team: (TeamPageDetails | null)
teamManagementEnabled: boolean
user: TeamPageUser
}
export interface TeamPageInvitation {
createdAt: string
email: string
expiresAt: string
id: string
invitedBy: string
role: TeamPageRole
status: InvitationStatus
}
export interface TeamPageMember {
email: string
joinedAt: string
name: string
role: TeamPageRole
/**
 * Vaults this person joined without, because the key had changed since the Invitation. Only
 * the ones the reader manages.
 */
skippedVaults: string[]
userId: string
}
export interface TeamPageDetails {
createdAt: string
id: string
imageUrl: (string | null)
memberCount: string
memberLimit: (number | null)
name: string
ownerId: string
ownerName: string
updatedAt: string
userRole: TeamPageRole
}
export interface TeamPageUser {
email: string
id: string
name: string
}
/**
 * The fields of the signed-in User that only the Server holds. Name, email, Team and Secret
 * Key hint are local (`AccountStatus.display_identity`); no key material ever crosses here.
 */
export interface CurrentUserData {
hasRecoveryKey: boolean
role: TeamPageRole
}
export interface BillingEntitlementsData {
billingEnabled: boolean
entitlements: BillingEntitlementFlags
isActive: boolean
limits: BillingEntitlementLimits
mode: BillingDeploymentMode
plan: BillingPlanId
status: BillingSubscriptionStatus
}
export interface BillingEntitlementFlags {
attachments: boolean
billingPortal: boolean
sentinel: boolean
shareLinks: boolean
teamManagement: boolean
vaultSharing: boolean
}
/**
 * `None` is unlimited. Byte and count limits are canonical decimal strings on the wire.
 */
export interface BillingEntitlementLimits {
attachmentMaxFileSizeBytes: (string | null)
attachmentStorageBytes: (string | null)
shareLinks: (string | null)
sharedVaults: (string | null)
}
/**
 * The subscription as the owner or an admin sees it. Payment-provider customer, price and
 * subscription identifiers stay on the Server; only whether a customer exists is exposed.
 */
export interface BillingStatusData {
cancelAtPeriodEnd: boolean
currentPeriodEnd: (string | null)
enabled: boolean
hasBillingCustomer: boolean
isActive: boolean
plan: BillingPlanId
providerConfigured: boolean
requiresPayment: boolean
seatsPurchased: (number | null)
status: BillingSubscriptionStatus
}
export interface AttachmentUsageData {
attachmentsEnabled: boolean
committedStorageBytes: string
mode: BillingDeploymentMode
/**
 * `None` is unlimited.
 */
quotaBytes: (string | null)
}
/**
 * One signed-in Session of this User, as the Server lists it. Never carries a credential.
 */
export interface DeviceSession {
browserName: (string | null)
browserVersion: (string | null)
createdAt: string
deviceName: (string | null)
id: string
ipAddress: (string | null)
/**
 * This Device's own Session: the Server's mark, or the Session Core holds for the Account.
 */
isCurrentSession: boolean
lastActiveAt: string
osName: (string | null)
osVersion: (string | null)
platform: string
}
export interface TeamAdminData {
members: TeamPageMember[]
/**
 * `None` when the User has no current Team; `members` is then empty.
 */
team: (TeamPageDetails | null)
}
export interface TeamMemberAccess {
activeShareLinkCount: number
devices: TeamMemberDevice[]
shareLinkTotal: number
shareLinks: TeamMemberShareLink[]
userId: string
vaults: TeamMemberVaultAccess[]
}
export interface TeamMemberDevice {
browserName: (string | null)
deviceName: (string | null)
id: string
lastActiveAt: string
maskedIp: (string | null)
osName: (string | null)
}
export interface TeamMemberShareLink {
accessCount: number
expiresAt: string
id: string
isExpired: boolean
status: TeamMemberShareLinkStatus
}
export interface TeamMemberVaultAccess {
grantedAt: string
id: string
itemCount: number
name: string
role: VaultRole
}
export interface AuditLogData {
/**
 * Newest first, at most the query's `limit`.
 */
events: AuditLogEvent[]
/**
 * More matching events exist beyond `limit`.
 */
hasMore: boolean
}
export interface AuditLogEvent {
action: string
actionGroup: AuditActionGroup
actor: AuditEventActor
entity: AuditEventEntity
id: string
/**
 * The event's metadata as indented JSON text for display, or `None` when it has none.
 */
metadataJson: (string | null)
network: AuditEventNetwork
result: AuditEventResult
source: AuditEventSource
timestamp: string
}
export interface AuditEventActor {
email: (string | null)
name: (string | null)
userId: (string | null)
}
export interface AuditEventEntity {
id: (string | null)
type: (string | null)
}
export interface AuditEventNetwork {
fullIp: (string | null)
fullUserAgent: (string | null)
maskedIp: (string | null)
maskedUserAgent: (string | null)
}
/**
 * Presentation of verified durable metadata; timestamps retain decimal millisecond wire values.
 */
export interface TravelModePolicy {
enabled: boolean
hiddenVaultIds: string[]
serverEnabledAtMs: (string | null)
serverUpdatedAtMs: (string | null)
verifiedAtMs: (string | null)
}
/**
 * Transient setup disclosure: never part of an observation or persisted projection.
 */
export interface DeviceSetupDisclosure {
accountId: string
email: string
incarnation: string
lockEpoch: string
secretKey: string
serverUrl: string
teamName: (string | null)
}
export interface AccountUnlockResult {
accountId: string
failure: (RuntimeErrorCode | null)
}
export interface BiometricAccountAvailability {
accountId: string
enabled: boolean
failure: (BiometricFailure | null)
}
export interface BiometricHardware {
hasHardware: boolean
isEnrolled: boolean
kind: (BiometricKind | null)
}
export interface BiometricAccountUnlock {
accountId: string
/**
 * None means the explicitly requested Account unlocked successfully.
 */
failure: (BiometricFailure | null)
}
/**
 * One Account as "Reset local data" names it.
 */
export interface LocalDataAccount {
accountId: string
displayIdentity: (AccountDisplayIdentity | null)
/**
 * Absent when the stored changes cannot be counted.
 */
unsentChanges: (number | null)
}
/**
 * The non-secret identity a host may render for one installed Account.
 */
export interface AccountDisplayIdentity {
email: string
name: string
secretKeyHint: string
serverUrl: string
teamAvatarUrl: (string | null)
teamName: (string | null)
}
/**
 * A new share link. `share_url` opens the shared Item, and no other copy of it exists.
 */
export interface CreatedShareLink {
expiresAt: string
shareLinkId: string
shareUrl: string
}
export interface ShareLinkSummary {
accessCount: number
accessMode: ShareAccessMode
allowedEmails: ShareAllowedEmail[]
createdAt: string
expiresAt: string
id: string
isOneTimeUse: boolean
lastAccessedAt: (string | null)
maxAccessCount: (number | null)
status: ShareLinkStatus
}
export interface ShareAllowedEmail {
email: string
verified: boolean
}
export interface ShareAccessLog {
accessedAt: string
accessedByEmail: (string | null)
failureReason: (string | null)
id: string
ipAddress: (string | null)
success: boolean
userAgent: (string | null)
}
export interface RuntimeError {
code: RuntimeErrorCode
message: string
teamPageProblem?: (TeamPageProblem | null)
}
export interface TeamPageProblem {
code: ErrorCode
fieldErrors: TeamPageFieldError[]
message: string
requestId: string
retryAfterSeconds: (number | null)
retryable: boolean
status: number
}
export interface TeamPageFieldError {
code: string
pointer: string
}
/**
 * Plaintext only the foreground, scoped Export loan can deliver.
 */
export interface VaultExportProjection {
accountId: string
items: VaultExportItem[]
replicaRevision: string
vaults: VaultProjection[]
}
export interface VaultExportItem {
accountId: string
attachments?: AttachmentProjection[]
createdAt: string
data: ItemDraft
deletedAt?: (string | null)
favorite: boolean
itemId: string
status: ItemProjectionStatus
updatedAt: string
vaultId: string
}
export interface AttachmentProjection {
accountId: string
attachmentId: string
contentType: string
createdAt: string
fileSize: number
itemId: string
name: string
uploadedBy: string
vaultId: string
}
export interface LoginItemData {
customFields?: CustomField[]
note?: (string | null)
notes?: (string | null)
passkeys?: Passkey[]
password?: (string | null)
passwordHistory?: PasswordHistoryEntry[]
tags?: string[]
title: string
totpAccountName?: (string | null)
totpAlgorithm?: (TotpAlgorithm | null)
totpDigits?: (TotpDigits | null)
totpIssuer?: (string | null)
totpPeriod?: (number | null)
totpSecret?: (string | null)
url?: (string | null)
urls?: string[]
username?: (string | null)
}
export interface CustomField {
id: string
label: string
type: CustomFieldKind
value: string
}
export interface Passkey {
algorithm: number
createdAt: string
credentialId: string
lastUsedAt?: (string | null)
privateKey: string
publicKey: string
rpId: string
rpName: string
signCount: number
status?: (PasskeyStatus | null)
statusReason?: (PasskeyStatusReason | null)
statusUpdatedAt?: (string | null)
transports: string[]
userDisplayName: string
userHandle: string
userName: string
}
export interface PasswordHistoryEntry {
changedAt: string
password: string
}
export interface SecureNoteItemData {
customFields?: CustomField[]
note: string
notes?: (string | null)
tags?: string[]
title: string
}
export interface CreditCardItemData {
billingAddress?: (string | null)
cardNumber?: (string | null)
cardholderName?: (string | null)
customFields?: CustomField[]
cvv?: (string | null)
expiryDate?: (string | null)
notes?: (string | null)
tags?: string[]
title: string
totpAccountName?: (string | null)
totpAlgorithm?: (TotpAlgorithm | null)
totpDigits?: (TotpDigits | null)
totpIssuer?: (string | null)
totpPeriod?: (number | null)
totpSecret?: (string | null)
}
export interface IdentityItemData {
addresses?: Address[]
customFields?: CustomField[]
dateOfBirth?: (string | null)
driversLicense?: (string | null)
email?: (string | null)
firstName?: (string | null)
lastName?: (string | null)
middleName?: (string | null)
notes?: (string | null)
passportNumber?: (string | null)
phoneNumbers?: PhoneNumber[]
ssn?: (string | null)
tags?: string[]
title: string
totpAccountName?: (string | null)
totpAlgorithm?: (TotpAlgorithm | null)
totpDigits?: (TotpDigits | null)
totpIssuer?: (string | null)
totpPeriod?: (number | null)
totpSecret?: (string | null)
}
export interface Address {
city: string
country: string
id: string
state: string
street: string
zip: string
}
export interface PhoneNumber {
id: string
label: string
number: string
}
export interface AuthenticatorItemData {
customFields?: CustomField[]
linkedItemId?: (string | null)
notes?: (string | null)
tags?: string[]
title: string
totpAccountName?: (string | null)
totpAlgorithm?: (TotpAlgorithm | null)
totpDigits?: (TotpDigits | null)
totpIssuer?: (string | null)
totpPeriod?: (number | null)
totpSecret: string
}
/**
 * One Vault as an Items reader needs it: enough to label it and to know what may be written.
 */
export interface VaultProjection {
icon?: (string | null)
imageUrl?: (string | null)
/**
 * Somebody lost access since the last new key. Owners and admins can replace it.
 */
keyRotationDue: boolean
name: string
/**
 * This Account's membership in the Vault. A host derives "may I write an Item here"
 * from it (anything but `ReadOnly`), and the manage affordances an Owner or Admin has
 * and a Member does not. The first slice's narrower create rule filters on the Vault
 * type as well.
 */
role: ("owner" | "admin" | "member" | "read-only")
/**
 * Set while the Vault has a new key that Core could not check. The Vault can be read, and
 * nothing is saved or shared in it until `ConfirmVaultKey` names this key.
 */
unconfirmedKeyId?: (string | null)
vaultId: string
vaultType: VaultProjectionType
}
export interface TravelModeProjection {
accountId: string
enforcement: TravelModeEnforcement
lastVerifiedPolicy: (TravelModePolicy | null)
revision: string
}
export interface WritableVaultCatalogProjection {
revision: string
vaults: WritableVaultProjection[]
}
/**
 * Non-secret authority metadata for every currently unlocked writable Vault on this Device.
 */
export interface WritableVaultProjection {
accountId: string
icon?: (string | null)
imageUrl?: (string | null)
name: string
role: VaultProjectionRole
vaultId: string
vaultType: VaultProjectionType
}
export interface ItemsProjection {
accountId: string
items: ItemProjection[]
replicaRevision: string
/**
 * Items that no key of this Device opens, although everything here is up to date.
 */
unreadable?: UnreadableItem[]
/**
 * Changes that the Server refused, until the person has decided about them. Also those that no
 * Item in the list shows, such as a change in a Vault that is gone.
 */
unsaved?: UnsavedChange[]
/**
 * The Vaults these Items live in, so a host can name one and can tell a reader from a
 * writer without asking a second source. Present for the first slice's create affordance;
 * full Vault metadata still belongs to the read path that owns it.
 */
vaults: VaultProjection[]
}
export interface ItemProjection {
accountId: string
attachments?: AttachmentProjection[]
createdAt: string
data: PublicItemDraft
deletedAt?: (string | null)
duplicateSourceGuard?: (ItemDuplicateGuard | null)
editGuard?: (ItemEditGuard | null)
favorite: boolean
itemId: string
status: ItemProjectionStatus
/**
 * Only for a change that was not saved. It is then about this change and not about an Item.
 */
unsaved?: (UnsavedMark | null)
updatedAt: string
vaultId: string
}
/**
 * Ordinary callers can edit the Login fields shown in the UI, never its credential array.
 */
export interface PublicLoginItemData {
customFields?: CustomField[]
note?: (string | null)
notes?: (string | null)
passkeys?: PublicPasskey[]
password?: (string | null)
passwordHistory?: PasswordHistoryEntry[]
tags?: string[]
title: string
totpAccountName?: (string | null)
totpAlgorithm?: (TotpAlgorithm | null)
totpDigits?: (TotpDigits | null)
totpIssuer?: (string | null)
totpPeriod?: (number | null)
totpSecret?: (string | null)
url?: (string | null)
urls?: string[]
username?: (string | null)
}
export interface PublicPasskey {
algorithm: number
createdAt: string
credentialId: string
lastUsedAt?: (string | null)
publicKey: string
/**
 * Stale-selection evidence over the exact persisted public-key String, not a trust root.
 */
publicKeyFingerprint: string
rpId: string
rpName: string
signCount: number
status?: (PasskeyStatus | null)
statusReason?: (PasskeyStatusReason | null)
statusUpdatedAt?: (string | null)
transports: string[]
userDisplayName: string
userHandle: string
userName: string
}
/**
 * Selection evidence for same-Vault Duplicate. This names either one confirmed Item version
 * or one exact locally accepted encrypted overlay, never a synthetic confirmed authority row.
 */
export interface ItemDuplicateGuard {
accountId: string
incarnationId: string
lockEpoch: string
replicaRevision: string
source: DuplicateSourceGuard
sourceItemId: string
vaultId: string
}
/**
 * Stateless evidence of the authoritative Item version the caller actually edited.
 */
export interface ItemEditGuard {
accountId: string
incarnation: string
itemId: string
itemVersion: number
lockEpoch: string
vaultId: string
}
/**
 * Which change was not saved, and why.
 */
export interface UnsavedMark {
operationId: string
rejectionCode: string
}
/**
 * An Item of which nothing can be shown.
 */
export interface UnreadableItem {
itemId: string
vaultId: string
}
/**
 * A change that the Server refused for good. It is only on this Device.
 */
export interface UnsavedChange {
acceptedAt: string
/**
 * Whether the person wrote something that exists only here. Then it can be saved as new.
 */
hasContent: boolean
/**
 * Empty when the change is about the Vault itself.
 */
items: UnsavedItem[]
kind: OperationProjectionKind
operationId: string
rejectionCode: string
vaultId: string
}
export interface UnsavedItem {
itemId: string
/**
 * Absent when no key on this Device opens the content.
 */
title: (string | null)
}
/**
 * Non-secret progress of accepted Operations. An applied one is named until the Runtime ends.
 */
export interface OperationsProjection {
accountId: string
operations: OperationProjection[]
replicaRevision: string
}
export interface OperationProjection {
importedCount: (number | null)
kind: OperationProjectionKind
operationId: string
rejectionCode: (string | null)
resolution: OperationResolution
}
export interface RuntimeStatusProjection {
accountId: (string | null)
accounts: AccountStatus[]
closed: boolean
revision: string
}
export interface AccountStatus {
access: AccountAccessState
accountId: string
displayIdentity?: (AccountDisplayIdentity | null)
/**
 * Unsent changes that could not be read any more, until the person has seen the notice.
 */
lostChanges?: number
replicaRevision: string
unlockCapabilities: AccountUnlockCapabilities
waitingReason?: (AccountWaitingReason | null)
}
/**
 * Core-supported Account unlock actions. Biometric eligibility retains its dedicated projection.
 * Desktop authorization may require opening or reconnecting Desktop before its explicit ceremony.
 */
export interface AccountUnlockCapabilities {
desktop: boolean
password: boolean
signIn: boolean
}
/**
 * The admin console's filters as typed fields. Core validates every one of them and builds
 * the Server query itself; a host never supplies a URL, query string or cursor.
 */
export interface AuditLogQuery {
actionGroup: AuditActionGroupFilter
/**
 * A member's User id, or `None` for every actor.
 */
actorUserId: (string | null)
/**
 * RFC 3339 instants; `from` must not be after `to`.
 */
from: (string | null)
/**
 * How many of the newest matching events to return, `1..=MAX_AUDIT_LOG_EVENTS`.
 */
limit: number
result: AuditResultFilter
/**
 * Free text over action, entity id and metadata; blank is no filter.
 */
search: (string | null)
to: (string | null)
}
/**
 * Ordinary callers can edit the Login fields shown in the UI, never its credential array.
 */
export interface EditableLoginItemData {
customFields?: CustomField[]
note?: (string | null)
notes?: (string | null)
password?: (string | null)
passwordHistory?: PasswordHistoryEntry[]
tags?: string[]
title: string
totpAccountName?: (string | null)
totpAlgorithm?: (TotpAlgorithm | null)
totpDigits?: (TotpDigits | null)
totpIssuer?: (string | null)
totpPeriod?: (number | null)
totpSecret?: (string | null)
url?: (string | null)
urls?: string[]
username?: (string | null)
}
/**
 * One plaintext Import draft. The host supplies only category data and Favorite; Rust owns the
 * final Item identity, ciphertext, and immutable batch request.
 */
export interface ImportItemDraft {
draft: ItemDraft
favorite: boolean
}
export interface CreateShareDraft {
accessMode: ShareAccessMode
allowedEmails?: string[]
expiresIn: ShareExpiration
isOneTimeUse: boolean
}
