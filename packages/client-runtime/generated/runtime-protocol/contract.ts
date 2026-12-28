/* eslint-disable */
/* This file is generated. Do not edit. */

export type FromDesktopApp = ({
type: "ready"
} | {
profile: string
type: "approved"
} | {
type: "declined"
} | {
accounts: BrowserAccount[]
approved: boolean
biometrics: boolean
colors: AppColors
epoch: string
type: "state"
} | {
answer: BrowserAnswer
epoch: string
id: string
type: "answer"
})
export type AppColors = ("light" | "dark" | "system")
export type BrowserAnswer = ({
hits: string[]
logins: LoginsForPage
rows: BrowserRow[]
type: "rows"
vaults: BrowserVault[]
} | {
data: PublicItemDraft
type: "details"
} | {
data: EditableLoginItemData
type: "loginEditor"
} | {
matches: boolean
type: "generated"
} | {
type: "noted"
} | {
made: NewPassword
type: "passwordMade"
} | {
passwords: MadePassword[]
type: "madePasswords"
} | {
code: string
type: "itemTotp"
} | {
type: "quietWebsites"
websites: string[]
} | {
forms: ShownForm[]
type: "shownForms"
} | {
own: ServerSignIn[]
type: "serverSignIns"
} | {
answer: ServerLogins
guards: ItemEditGuard[]
type: "serverLogins"
} | {
hasMore: boolean
type: "filledIn"
values: FilledValue[]
} | {
type: "itemValueRead"
value: string
} | {
suggestions: ItemSuggestions
type: "itemValuesSuggested"
} | {
setup: (TotpSetup | null)
type: "totpLinkRead"
} | {
count: number
type: "twinsCounted"
} | {
itemId: string
operationId: string
replicaRevision: string
type: "accepted"
} | {
field: ItemDraftField
type: "itemDraftRefused"
} | {
type: "itemDraftFits"
} | {
operationId: string
rejectionCode: string
type: "itemEditNotSaved"
} | {
type: "activityRecorded"
} | {
type: "elsewhere"
} | {
known: boolean
places: SavePlace[]
type: "places"
} | {
choices: BrowserPasskeyChoice[]
type: "choices"
} | {
created: CreatedPasskey
type: "created"
} | {
assertion: PasskeyAssertion
type: "used"
} | {
type: "exists"
} | {
type: "refused"
})
/**
 * The two schemes that most cards belong to.
 */
export type CardScheme = ("visa" | "mastercard")
export type ItemCategory = ("login" | "secure-note" | "credit-card" | "identity" | "authenticator")
/**
 * The second line of a row: whose Item it is.
 */
export type ItemDetail = ({
type: "text"
value: string
} | {
type: "cardEnd"
value: string
} | {
type: "secureNote"
})
export type ItemProjectionStatus = ("pending" | "authoritative" | "failed")
/**
 * What a website or a form asks for, in this order.
 */
export type ItemStep = (("username" | "password" | "code" | "number" | "expiry" | "cvv" | "note" | "postalAddress") | "address")
export type VaultColor = ("teal" | "blue" | "green" | "ochre" | "orange" | "red" | "pink" | "gray")
export type VaultRole = ("owner" | "admin" | "member" | "read-only")
export type VaultProjectionType = ("personal" | "team")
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
export type CustomFieldKind = ("text" | "password" | "email" | "url")
export type PasskeyStatus = ("active" | "suspect")
export type PasskeyStatusReason = ("manual" | "unknown-credential" | "signing-error" | "other")
export type TotpAlgorithm = ("SHA1" | "SHA256" | "SHA512")
export type TotpDigits = (6 | 7 | 8)
export type WordLanguage = ("en" | "de")
/**
 * How good a password is. For one that Bittery made it follows from the recipe.
 */
export type NewPasswordStrength = ("weak" | "fair" | "strong")
/**
 * What a page has a field for. The first three are in a Login, then come cards and identities.
 */
export type PageValue = (("userName" | "password" | "oneTimeCode" | "cardNumber" | "cardName" | "cardCvv" | "name" | "firstName" | "lastName" | "email" | "phone" | "street" | "city" | "state" | "postalCode" | "country" | "dateOfBirth") | "cardExpiry")
/**
 * A line in which something stands that cannot be right.
 */
export type ItemDraftField = ("title" | "cardNumber" | "expiryDate" | "dateOfBirth" | "totpSecret")
export type ObservationRequest = ({
accountId: string
type: "travelMode"
} | {
type: "writableVaultCatalog"
} | {
accountId: string
type: "items"
} | {
accountId: string
place: ItemPlace
/**
 * Absent as long as nobody has chosen one.
 */
sorting: (ItemSorting | null)
type: "itemList"
/**
 * Days begin at midnight where the person is.
 */
utcOffsetMinutes: number
} | {
accountId: string
type: "itemPlaces"
} | {
accountId: string
itemId: string
type: "openItem"
} | {
accountId: string
type: "operations"
} | {
accountId: (string | null)
type: "runtimeStatus"
})
/**
 * Which Items somebody looks at.
 */
export type ItemPlace = ({
type: "everything"
} | {
type: "favorites"
} | {
type: "vault"
vaultId: string
} | {
tag: string
type: "tag"
} | {
type: "trash"
})
export type ItemSorting = ("byVault" | "byUse" | "byName" | "byChange")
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
results: GivenAccess[]
type: "accessGiven"
} | {
type: "formerMemberHidden"
userId: string
} | {
type: "accountUnlocked"
userId: string
} | {
type: "waitingVaultDismissed"
userId: string
vaultId: string
} | {
type: "keyWordsRead"
words: KeyWords
} | {
role: TeamRole
teamId: string
type: "teamMemberRoleUpdated"
userId: string
} | {
teamId: string
type: "teamLeft"
} | {
/**
 * One of these Vaults kept its key because somebody is in it whom the person has not confirmed on
 * this Device. They look at the list first and then replace the key.
 */
membersChanged: boolean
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
accountId: string
type: "vaultMembersConfirmed"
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
invitationId: string
/**
 * Everything that the person needs: the whole address of the Server and the token.
 */
link: string
type: "teamInvitationCreated"
} | {
invitationId: string
type: "teamInvitationVaultsSet"
} | {
type: "teamInvitationUncertain"
} | {
invitationId: string
type: "teamInvitationCancelled"
} | {
invitationId: string
link: string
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
type: "nameChanged"
} | {
isRight: boolean
type: "emergencyKitChecked"
} | {
made: NewPassword
type: "passwordMade"
} | {
code: string
type: "itemTotp"
} | {
key: string
type: "itemTotpKey"
} | {
accountId: string
itemId: string
type: "itemMovedToAccount"
} | {
text: string
type: "emergencyKitWritten"
} | {
address: (string | null)
type: "serverCodeRead"
} | {
kit: (EmergencyKit | null)
type: "emergencyKitRead"
} | {
host: string
type: "serverRouteHost"
} | {
origins: (string[] | null)
type: "serverRoutes"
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
address: string
shareLinksOpen: boolean
type: "serverAddress"
} | {
status: BackupStatus
type: "backupStatus"
} | {
type: "shareLinksOpenSet"
} | {
outcome: TestMailOutcome
type: "testMail"
} | {
type: "vaultChanged"
vaultId: string
} | {
role: VaultRole
type: "vaultMemberRoleUpdated"
userId: string
vaultId: string
} | {
accountId: string
result: TravelModeCommandResult
type: "travelMode"
} | {
type: "activityRecorded"
} | {
type: "networkReturnNoted"
} | {
type: "languageSet"
} | {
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
export: VaultExport
type: "vaultsExported"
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
itemId: string
type: "versionChosen"
} | {
accountId: string
operationId: string
type: "unsavedChangeDismissed"
} | {
left: number
saved: number
type: "newerItemsSaved"
} | {
answer: ServerSearch
type: "serverSearched"
} | {
/**
 * Absent when the Server says none.
 */
hint: (string | null)
type: "secretKeyHintRead"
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
codeRequired: boolean
type: "recoveryBegun"
} | {
accepted: boolean
type: "recoveryCodeChecked"
} | {
type: "recoveryKeyRejected"
} | {
kit: EmergencyKit
type: "recoveryPrepared"
} | {
accountId: (string | null)
type: "accountRecovered"
} | {
type: "accountSetupDiscarded"
} | {
key: string
kit: EmergencyKit1
type: "accountKeyPrepared"
} | {
codeRequired: boolean
type: "emailChangePrepared"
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
operationId: string
rejectionCode: string
type: "itemEditNotSaved"
} | {
field: ItemDraftField
type: "itemDraftRefused"
} | {
type: "itemDraftFits"
} | {
result: OpenedImport
type: "importOpened"
} | {
action: ImportBatchAction
itemIds: string[]
operationId: string
reservation: string
type: "importBatchPlanned"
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
type: "noted"
} | {
passwords: MadePassword[]
type: "madePasswords"
} | {
type: "quietWebsites"
websites: string[]
} | {
forms: ShownForm[]
type: "shownForms"
} | {
answer: ServerLogins
type: "serverLogins"
} | {
own: ServerSignIn[]
type: "serverSignIns"
} | {
/**
 * Something of the Login is still to come, see `FillInNext`.
 */
hasMore: boolean
type: "filledIn"
/**
 * Only what was asked for and what the Item has.
 */
values: FilledValue[]
} | {
found: ItemSearchResult
type: "itemsFound"
} | {
type: "itemValueRead"
value: string
} | {
suggestions: ItemSuggestions
type: "itemValuesSuggested"
} | {
icon: string
type: "vaultIconSuggested"
} | {
count: number
type: "passwordsSeenCounted"
} | {
/**
 * Nothing if nobody was writing.
 */
draft: (FormDraft | null)
type: "draftRead"
} | {
/**
 * Without those in the Trash.
 */
items: number
trashed: number
type: "vaultItemsCounted"
} | {
count: number
type: "twinsCounted"
} | {
/**
 * Nothing if the text sets up no codes.
 */
setup: (TotpSetup | null)
type: "totpLinkRead"
} | {
logins: LoginsForPage
type: "loginsFound"
} | {
answer: WhatToSave
type: "whatToSave"
} | {
choices: PasskeyChoice[]
type: "passkeyChoices"
} | {
assertion: PasskeyAssertion
type: "passkeyUsed"
} | {
created: CreatedPasskey
type: "passkeyCreated"
} | {
type: "passkeyExists"
} | {
links: OwnShareLink[]
type: "ownShareLinks"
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
 * @maxItems 2
 */
failures?: []|[TeardownPhase]|[TeardownPhase, TeardownPhase]
scope: TeardownScope
status: TeardownStatus
type: "teardown"
})
export type RuntimeErrorCode = (("RUNTIME_CLOSED" | "CANCELLED" | "ACCOUNT_MISSING" | "AUTHENTICATION_REQUIRED" | "AUTHENTICATION_UNAVAILABLE" | "CREDENTIAL_UNAVAILABLE" | "STORAGE_UNAVAILABLE" | "RETRYABLE_TRANSPORT" | "VERSION_EVIDENCE_UNAVAILABLE" | "AUTHORITY_MISSING" | "ACCESS_DENIED" | "READ_ONLY" | "SIZE_REJECTED" | "SOURCE_FAILURE" | "SINK_FAILURE" | "INVARIANT_VIOLATION") | "RECIPIENT_KEY_CHANGED" | "CREDENTIALS_REJECTED" | "MASTER_PASSWORD_UNCHANGED" | "ACCOUNT_LOCKED" | "ACCOUNT_DELETED" | "NOT_APPLIED" | "OUTCOME_UNKNOWN" | "RATE_LIMITED" | "CONNECTION_REQUIRED" | "SERVER_CLOSED" | "SERVER_KEY_MISMATCH" | "SERVER_NAME_UNKNOWN" | "VAULT_KEY_SUPERSEDED" | "VAULT_MEMBERS_CHANGED" | "VAULT_HAS_CHANGED" | "VAULT_KEY_UNCONFIRMED" | "TRAVEL_MODE_ON" | "VAULT_NOT_CREATED" | "FILE_TOO_LARGE" | "FILE_LIMIT_REACHED")
export type TeamRole = ("owner" | "admin" | "member")
export type MyInvitationAction = ("accept" | "decline")
export type InvitationAdminAction = ("cancel" | "resend")
export type InvitationStatus = ("pending" | "accepted" | "declined" | "expired")
export type ShareLinkStatus = ("active" | "expired" | "exhausted" | "revoked")
export type AuditActionGroup = ("auth" | "team" | "vault" | "item" | "share" | "other")
export type TeamEventResult = ("success" | "failure")
export type EventSource = ("audit_log" | "share_access_log")
export type TestMailOutcome = ("sent" | "notSetUp" | "unreachable" | "noTls" | "signInRefused" | "refused" | "other")
export type TravelModeCommandResult = ({
type: "confirmed"
} | {
type: "retryRequired"
} | {
type: "uncertain"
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
export type UnconfirmedKeyReason = ("replaced" | "notMadeByYou")
export type BiometricFailure = (("unavailable" | "notEnrolled" | "notEnabled" | "passwordRequired" | "cancelled" | "failed" | "lockedOut" | "accountChanged" | "travelUnverified" | "storageUnavailable") | "enrollmentChanged")
export type BiometricKind = ("touchId" | "faceId" | "windowsHello" | "fingerprint" | "face" | "other")
/**
 * What is at an address that somebody typed.
 */
export type ServerSearch = ({
/**
 * Without mail nobody gets a code, neither for a link nor for a new master password.
 */
sendsMail: boolean
serverUrl: string
type: "found"
} | {
hasSecret: boolean
type: "closed"
} | {
type: "notEncrypted"
} | {
type: "keyChanged"
} | {
type: "noBittery"
} | {
type: "silent"
})
export type AccountAccessState = ("signedOut" | "locked" | "unlocked")
export type AccountDeletionOutcome = ({
/**
 * @maxItems 2
 */
failures?: []|[TeardownPhase]|[TeardownPhase, TeardownPhase]
type: "deleted"
} | {
type: "confirmationEmailMismatch"
} | {
type: "blocked"
})
/**
 * Closed, bounded failure vocabulary. It deliberately carries no host detail or identity.
 */
export type TeardownPhase = ("platformStorage" | "replica")
export type OpenedImport = ({
hash: string
isShared: boolean
type: "preview"
vaults: ImportVault[]
warnings: ImportWarning[]
} | {
code: ImportErrorCode
params: {
[k: string]: string
}
type: "failed"
})
export type ImportFileSource = ({
base64: string
type: "inline"
} | {
deflated: boolean
length: number
offset: number
size: number
type: "archive"
})
export type ImportVaultName = ("no-folder" | "no-collection" | "chrome-passwords" | "no-group")
export type ImportWarningCode = ("unresolved-reference" | "invalid-item" | "archived-skipped" | "deleted-skipped" | "missing-title" | "documents-skipped" | "attachments-skipped" | "category-fallback" | "totp-secret-missing" | "totp-kept-in-field" | "totp-settings-unsupported" | "reprompt-not-supported" | "unsupported-item-type" | "ssh-keys-skipped" | "passkeys-skipped" | "linked-field-skipped" | "sync-account-skipped" | "several-collections" | "structured-note" | "dashlane-missing" | "dashlane-extra" | "dashlane-exclusions" | "history-skipped" | "trash-skipped")
export type ImportErrorCode = ("unsupported-file-type" | "archive-read-failed" | "missing-export-data" | "read-export-data-failed" | "invalid-export-data-json" | "no-vaults-found" | "key-file-limit" | "unlock-limit" | "csv-empty-file" | "csv-malformed-quoting" | "csv-duplicate-header" | "csv-missing-header" | "csv-row-column-mismatch" | "csv-unknown-header-variant" | "bitwarden-encrypted-export-unsupported" | "bitwarden-attachment-export-unsupported" | "keepassxc-keepass1-export-unsupported" | "import-limit" | "import-damaged" | "import-unlock" | "import-unsupported" | "password-required")
export type ImportBatchAction = ("send" | "follow" | "unclear")
export type ShareRefusal = (("itemMissing" | "readOnly") | "nothingToShare")
export type ShareLinkAccessMode = ("anyone" | "email-restricted")
/**
 * The form that a draft belongs to.
 */
export type DraftPlace = ({
category: ItemCategory
type: "new"
} | {
itemId: string
type: "item"
})
/**
 * Whether to ask about a login that somebody typed.
 */
export type WhatToSave = ({
type: "nothing"
} | {
type: "elsewhere"
} | {
type: "locked"
} | {
accountId: string
type: "new"
/**
 * Where it fits best. The person sees who else is in there before anything is saved.
 */
vaultId: string
} | {
logins: LoginForPage[]
type: "changed"
})
export type TeardownScope = ({
accountId: string
type: "account"
} | {
type: "device"
})
export type TeardownStatus = ("complete" | "incomplete")
export type ErrorCode = ("INTERNAL_ERROR" | "BAD_REQUEST" | "NOT_FOUND" | "FORBIDDEN" | "UNAUTHORIZED" | "DEVICE_SIGNED_OUT" | "REMOVED_FROM_TEAM" | "ACCOUNT_DELETED" | "SERVER_CLOSED" | "SERVER_NAME_UNKNOWN" | "SHARE_LINKS_DISABLED" | "CONFLICT" | "RATE_LIMITED" | "PAYLOAD_TOO_LARGE" | "FILE_LIMIT_REACHED" | "INVALID_REQUEST" | "UNSUPPORTED_MEDIA_TYPE" | "PRECONDITION_REQUIRED" | "API_ROUTE_NOT_FOUND" | "METHOD_NOT_ALLOWED" | "INVALID_QUERY" | "INVALID_PAGE_LIMIT" | "INVALID_LIMIT" | "INVALID_CURSOR" | "INVALID_IF_MATCH" | "INVALID_VERSION" | "INVALID_EMAIL" | "ACCOUNT_DELETION_CONFIRMATION_MISMATCH" | "ACCOUNT_DELETION_BLOCKED" | "FIELD_CANNOT_BE_CLEARED" | "SEARCH_TOO_LONG" | "INVALID_IDEMPOTENCY_KEY" | "IDEMPOTENCY_NOT_ALLOWED" | "INVALID_OPERATION_ID" | "OPERATION_ID_REUSED" | "OPERATION_OUTCOME_NOT_FOUND" | "VAULT_KEY_SUPERSEDED" | "ALREADY_VAULT_MEMBER" | "RECENT_SIGN_IN_REQUIRED" | "ACCOUNT_LOCKED")
export type RuntimeProjection = ({
type: "travelMode"
value: TravelModeProjection
} | {
type: "writableVaultCatalog"
value: WritableVaultCatalogProjection
} | {
type: "items"
value: ItemsProjection
} | {
type: "itemsUpdate"
value: ItemsUpdate
} | {
type: "itemList"
value: ItemListProjection
} | {
type: "itemPlaces"
value: ItemPlacesProjection
} | {
type: "openItem"
value: OpenItemProjection
} | {
type: "operations"
value: OperationsProjection
} | {
type: "runtimeStatus"
value: RuntimeStatusProjection
})
/**
 * Who changed an Item last.
 */
export type ItemAuthor = ({
type: "you"
} | {
name: string
type: "member"
} | {
type: "formerMember"
})
export type DuplicateSourceGuard = ({
itemVersion: number
type: "authoritative"
} | {
operationId: string
type: "acceptedOverlay"
})
export type OperationProjectionKind = ("createVault" | "updateVault" | "deleteVault" | "createItem" | "updateItem" | "setItemFavorite" | "trashItem" | "restoreItem" | "moveItem" | "permanentlyDeleteItem" | "importItems")
/**
 * What Items have in common that stand below each other.
 */
export type ItemHeading = ({
type: "inVault"
vaultId: string
} | {
letter: string
type: "letter"
} | {
type: "today"
} | {
type: "yesterday"
} | {
type: "lastWeek"
} | {
isNow: boolean
month: number
type: "month"
year: number
} | {
type: "neverUsed"
})
export type OperationResolution = ("pending" | "applied" | "rejected")
export type AccountWaitingReason = ("reauthenticationRequired" | "deviceSignedOut" | "removedFromTeam" | "accountDeleted" | "serverClosed" | "serverKeyMismatch")
export type RuntimeRequest = ({
accountId: string
type: "giveAccess"
userIds: string[]
vaults: VaultAccess[]
} | {
accountId: string
type: "dismissWaitingVault"
userId: string
vaultId: string
} | {
accountId: string
type: "hideFormerMember"
userId: string
} | {
accountId: string
type: "readKeyWords"
userId: (string | null)
} | {
accountId: string
role: TeamRole
teamId: string
type: "updateTeamMemberRole"
userId: string
} | {
accountId: string
teamId: string
type: "leaveTeam"
} | {
accountId: string
lockAccount: boolean
teamId: string
type: "removeTeamMember"
userId: string
} | {
accountId: string
teamId: string
type: "unlockAccount"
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
type: "confirmVaultMembers"
userIds: string[]
vaultId: string
} | {
accountId: string
type: "listMyTeamInvitations"
} | {
accountId: string
invitationId: string
linkToken: (string | null)
type: "acceptMyTeamInvitation"
} | {
accountId: string
invitationId: string
linkToken: (string | null)
type: "declineMyTeamInvitation"
} | {
accountId: string
email: string
role: TeamRole
teamId: string
type: "createTeamInvitation"
vaults: VaultAccess[]
} | {
accountId: string
invitationId: string
teamId: string
type: "setTeamInvitationVaults"
vaults: VaultAccess[]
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
name: string
type: "changeName"
} | {
accountId: string
lastCharacters: string
type: "checkEmergencyKit"
} | {
recipe: PasswordRecipe
type: "makePassword"
} | {
kit: EmergencyKit
type: "writeEmergencyKit"
} | {
text: string
type: "readServerCode"
} | {
text: string
type: "readEmergencyKit"
} | {
accountId: string
type: "readServerRoutes"
} | {
accountId: string
address: string
type: "inspectServerRoute"
} | {
accountId: string
address: string
remove: boolean
type: "changeServerRoute"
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
role: VaultRole
type: "updateVaultMemberRole"
userId: string
vaultId: string
} | {
accountId: string
type: "readBackupStatus"
} | {
accountId: string
type: "readServerAddress"
} | {
accountId: string
open: boolean
type: "setShareLinksOpen"
} | {
accountId: string
type: "sendTestMail"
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
masterPassword: string
type: "disableTravelMode"
} | {
accountId: string
/**
 * Everything else goes from every Device, also what somebody shares later.
 */
stayingVaultIds: string[]
type: "enableTravelMode"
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
accountId: string
type: "saveNewerItems"
vaultId?: (string | null)
} | {
accountId: string
guard: ItemEditGuard
keep: VersionToKeep
operationId: string
type: "chooseVersion"
} | {
name: string
type: "suggestVaultIcon"
} | {
address: string
type: "confirmServerKey"
} | {
address: string
/**
 * The person allows plain HTTP to another computer.
 */
insecureTransportConfirmed: boolean
type: "findServer"
} | {
email: string
insecureTransportConfirmed: boolean
serverUrl: string
type: "readSecretKeyHint"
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
serverUrl: string
type: "completeSignup"
/**
 * What the first Vault is called, in the language of the person.
 */
vaultName: string
} | {
email: string
insecureTransportConfirmed: boolean
serverUrl: string
type: "sendRecoveryCode"
} | {
code: string
email: string
insecureTransportConfirmed: boolean
serverUrl: string
type: "verifyRecovery"
} | {
recoveryKey: string
type: "prepareRecovery"
} | {
newMasterPassword: string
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
currentMasterPassword: string
newEmail: string
type: "prepareEmailChange"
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
type: "recordActivity"
} | {
type: "recheckDevice"
} | {
type: "networkReturned"
} | {
language: WordLanguage
type: "setLanguage"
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
items: number
trashed: number
type: "deleteVault"
vaultId: string
} | {
accountId: string
/**
 * Absent when it stays as it is.
 */
color?: (VaultColor | null)
icon: VaultTextPatch
name: (string | null)
/**
 * Two to five characters without spaces, for example the initials of a customer.
 */
shortForm?: ({
type: "unchanged"
} | {
type: "clear"
} | {
type: "set"
value: string
})
type: "updateVault"
vaultId: string
} | {
accountId: string
/**
 * Without a choice it gets the one that is used least.
 */
color?: (VaultColor | null)
icon: string
name: string
shortForm?: (string | null)
type: "createVault"
vaultType: CreateVaultType
} | {
accountId: string
draft: EditableItemDraft
type: "createItem"
vaultId: string
} | {
accountId: string
format: ImportFormat
keyFile: (string | null)
password: (string | null)
sources: ImportSource[]
type: "openImport"
} | {
accountId: string
count: number
reservation: (string | null)
type: "planImportBatch"
} | {
accountId: string
/**
 * @maxItems 200
 */
items: ImportItemDraft[]
reservation?: (string | null)
type: "importItems"
vaultId: string
} | {
accountId: string
draft: EditableItemDraft
guard: ItemEditGuard
itemId: string
/**
 * The credential IDs of passkeys that the Login loses with this edit. All others stay with it.
 */
removedPasskeys?: string[]
/**
 * The Vault that the Item goes to with this edit. It is one change, so nobody in the Vault that it
 * leaves gets the new content, also when the Server refuses it. New files and new names follow
 * afterwards, each with `vault_id`.
 */
targetVaultId?: (string | null)
type: "updateItem"
} | {
accountId: string
/**
 * The form in the words of the host. Only the same host reads it again, without its files.
 */
content: string
place: DraftPlace
type: "keepDraft"
vaultId: string
} | {
accountId: string
type: "readDraft"
} | {
accountId: string
type: "dropDraft"
} | {
accountId: string
type: "countVaultItems"
vaultId: string
} | {
accountId: string
draft: EditableItemDraft
guard: ItemEditGuard
type: "checkItemDraft"
} | {
address: string
type: "findLogins"
} | {
accountId: string
address: string
isForeign: boolean
itemId: string
/**
 * Where somebody is, for example a tab. With it the rest of a Login comes by itself on the pages
 * after this one, through `FillInNext`.
 */
place: (string | null)
type: "fillIn"
wanted: PageValue[]
} | {
address: string
place: string
type: "fillInNext"
userName: (string | null)
wanted: PageValue[]
} | {
accountId: (string | null)
address: string
type: "findServerLogins"
} | {
accountId: string
address: string
itemId: string
type: "useServerLogin"
} | {
accountId: string
address: string
itemId: (string | null)
type: "setServerSignIn"
} | {
accountId: string
type: "readServerSignIns"
} | {
accountId: string
address: string
belongs: boolean
itemId: string
type: "setLoginAddress"
} | {
accountId: (string | null)
page: string
type: "findWhatToSave"
typed: TypedLogin
} | {
accountId: string
itemId: string
password: string
type: "setLoginPassword"
} | {
accountId: string
itemId: string
link: string
type: "setLoginCode"
} | {
allowed: string[]
origin: string
rpId: (string | null)
type: "findPasskeys"
} | {
origin: string
rpId: (string | null)
type: "findPasskeyPlaces"
userName: string
} | {
accountId: string
passkey: PasskeyUse
type: "usePasskey"
} | {
accountId: string
passkey: NewPasskey
type: "createPasskey"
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
query: string
type: "searchItems"
/**
 * The Vault that somebody looks at. What is in it comes first.
 */
vaultId: (string | null)
} | {
accountId: string
type: "suggestItemValues"
/**
 * The Vault that the Item goes into.
 */
vaultId: string
/**
 * The line that somebody writes in. Nothing for a form that has just opened.
 */
written: (WrittenLine | null)
} | {
accountId: string
category: ItemCategory
title: string
type: "countTwins"
vaultId: string
} | {
accountId: string
type: "countPasswordsSeen"
vaultIds: string[]
} | {
link: string
type: "readTotpLink"
} | {
accountId: string
itemId: string
step: ItemStep
type: "readItemValue"
} | {
accountId: string
itemId: string
type: "noteItemUsed"
} | {
accountId: string
type: "noteVaultOpened"
vaultId: string
} | {
accountId: string
/**
 * The page that it is for, if the host knows it. Core keeps only the website.
 */
address: (string | null)
password: string
type: "noteMadePassword"
waitsFor: (string | null)
} | {
accountId: string
type: "readMadePasswords"
} | {
accountId: string
address: string
form: ShownForm
type: "noteShownForm"
} | {
address: string
type: "findShownForms"
} | {
accountId: string
address: string
isQuiet: boolean
type: "setQuietWebsite"
} | {
accountId: string
type: "readQuietWebsites"
} | {
accountId: string
isOn: boolean
type: "setWebsiteIcons"
} | {
accountId: string
isOn: boolean
type: "setLeakCheck"
} | {
accountId: string
isHandled: boolean
itemId: string
type: "notePasswordHandled"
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
targetAccountId: string
targetVaultId: string
type: "moveItemToAccount"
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
type: "listOwnShareLinks"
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
/**
 * Where the Item has to be. If it is somewhere else by then, the Server hears nothing.
 */
vaultId?: (string | null)
} | {
accountId: string
attachmentId: string
type: "deleteAttachment"
/**
 * As in `RenameAttachment`.
 */
vaultId?: (string | null)
} | {
accountId: string
masterPassword: string
type: "exportVaults"
vaultIds: string[]
} | {
accountId: string
itemId: string
type: "itemTotp"
} | {
accountId: string
itemId: string
type: "itemTotpKey"
} | {
accountId: string
attachmentId: string
type: "downloadAttachment"
} | {
accountId: string
contentType: string
fileSize: string
importFile?: (ImportUpload | null)
itemId: string
name: string
type: "uploadAttachment"
/**
 * As in `RenameAttachment`.
 */
vaultId?: (string | null)
})
/**
 * What a new password is made of. What is left out has the value that suits most people.
 */
export type PasswordRecipe = ({
digits: boolean
length: number
symbols: boolean
type: "characters"
} | {
count: number
language: WordLanguage
type: "words"
})
export type AuditActionGroupFilter = ("all" | "auth" | "team" | "vault" | "item" | "share" | "other")
export type AuditResultFilter = ("all" | "success" | "failure")
export type CreateVaultType = ("personal" | "shared")
export type VersionToKeep = ("own" | "theirs")
export type AccountKeyKind = ("secretKey" | "recoveryKey")
/**
 * The two keys are the ones that `PrepareAccountKey` created.
 */
export type CredentialChange = ({
newMasterPassword: string
type: "masterPassword"
} | {
/**
 * From the mail to the new address, if the Server asked for one.
 */
code: (string | null)
newEmail: string
type: "email"
} | {
type: "secretKey"
} | {
type: "recoveryKey"
})
export type VaultTextPatch = ({
type: "unchanged"
} | {
type: "clear"
} | {
type: "set"
value: string
})
/**
 * A normal Create or Update cannot submit a credential or the Password history, even if the caller
 * forges JSON. Core keeps both with the Item.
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
export type ImportFormat = ("1password-1pux" | "bittery-bttrx" | "bitwarden" | "chrome" | "firefox" | "keepassxc" | "keepass1" | "safari" | "1password-csv" | "lastpass" | "nordpass" | "dashlane" | "kdbx")
export type PasskeyPlace = ({
itemId: string
type: "login"
} | {
type: "newLogin"
vaultId: string
})
/**
 * What somebody has just written in the form of a new Item.
 */
export type WrittenLine = ({
line: "loginTitle"
text: string
} | {
line: "website"
text: string
} | {
line: "cardNumber"
text: string
} | {
line: "identityTitle"
text: string
} | {
firstName: string
lastName: string
line: "personName"
})
export type ShareExpiration = ("1hour" | "1day" | "7days" | "14days" | "30days")
export type ToDesktopApp = ({
profile: (string | null)
type: "hello"
} | {
type: "connect"
} | {
type: "open"
} | {
type: "askToUnlock"
withBiometrics: boolean
} | {
type: "lock"
} | {
id: string
type: "cancel"
} | {
accountId: string
action: BrowserAction
epoch: string
id: string
page: BrowserPage
type: "act"
})
export type BrowserAction = ({
category: (ItemCategory | null)
include: (string | null)
query: (string | null)
type: "browse"
vaultId: (string | null)
} | {
guard: ItemEditGuard
type: "details"
} | {
guard: ItemEditGuard
type: "editLogin"
} | {
/**
 * Only a password generated for this website can be saved without a prompt.
 */
automatic: boolean
data: EditableLoginItemData
type: "createLogin"
vaultId: string
} | {
data: EditableLoginItemData
guard: ItemEditGuard
targetVaultId: (string | null)
type: "updateLogin"
} | {
confirmedFor: (string | null)
guard: ItemEditGuard
place: (string | null)
/**
 * The origin shown with the choice. Navigation invalidates it even within a domain.
 */
shownOrigin: string
type: "fillFields"
wanted: PageValue[]
} | {
guard: ItemEditGuard
place: string
type: "continueFill"
userName: (string | null)
wanted: PageValue[]
} | {
type: "findServerLogins"
} | {
guard: ItemEditGuard
type: "useServerLogin"
} | {
address: string
type: "findShownForms"
} | {
guard: ItemEditGuard
password: string
type: "changePassword"
} | {
guard: ItemEditGuard
type: "undoPassword"
} | {
password: string
type: "wasGenerated"
} | {
recipe: PasswordRecipe
type: "makePassword"
} | {
type: "readQuietWebsites"
} | {
address: string
isQuiet: boolean
type: "setQuietWebsite"
} | {
type: "readServerSignIns"
} | {
address: string
guard: (ItemEditGuard | null)
type: "setServerSignIn"
} | {
address: (string | null)
password: string
type: "noteMadePassword"
waitsFor: (string | null)
} | {
type: "readMadePasswords"
} | {
guard: ItemEditGuard
type: "itemTotp"
} | {
guard: ItemEditGuard
type: "noteItemUsed"
} | {
guard: ItemEditGuard
step: ItemStep
type: "readItemValue"
} | {
link: string
type: "readTotpLink"
} | {
type: "suggestItemValues"
vaultId: string
written: (WrittenLine | null)
} | {
category: ItemCategory
title: string
type: "countTwins"
vaultId: string
} | {
type: "recordActivity"
} | {
data: EditableLoginItemData
guard: ItemEditGuard
type: "checkItemDraft"
} | {
address: string
form: ShownForm
type: "noteShownForm"
} | {
address: string
belongs: boolean
guard: ItemEditGuard
type: "setLoginAddress"
} | {
guard: ItemEditGuard
type: "trashItem"
} | {
guard: ItemEditGuard
targetVaultId: string
type: "moveItem"
} | {
guard: ItemEditGuard
link: string
type: "setLoginCode"
} | {
password: string
submittedOrigin: string
type: "savePlaces"
userName: string
} | {
question: BrowserPasskey
type: "passkeys"
} | {
choice: BrowserPasskeyChoice
question: BrowserPasskey
type: "choosePasskey"
})
export type BrowserPasskey = ({
allowed: string[]
challenge: string
kind: "use"
mustVerify: boolean
rpId: (string | null)
} | {
challenge: string
excluded: string[]
kind: "create"
mustVerify: boolean
rpId: (string | null)
rpName: string
userDisplayName: string
userId: string
userName: string
})

export interface RuntimeProtocolContract {
from_desktop_app: FromDesktopApp
observation: ObservationRequest
outcome: RuntimeOutcome
projection: RuntimeProjection
request: RuntimeRequest
to_desktop_app: ToDesktopApp
}
export interface BrowserAccount {
accountId: string
/**
 * To tell otherwise identical choices apart when several Accounts are open.
 */
label: (string | null)
offline?: (OfflineStatus | null)
}
/**
 * The person sees what was complete at some time. A change after that may be missing.
 */
export interface OfflineStatus {
/**
 * `None` when this Device never had everything.
 */
completeAt: (string | null)
}
/**
 * The logins for a page. When none fits, `similar` says whether its address looks like a saved one.
 */
export interface LoginsForPage {
/**
 * A phone named a page at home without its port, so nobody knows which service is open there. Then
 * nothing fits, and nothing may be offered beforehand. Every choice needs `is_foreign`, and no Login
 * can keep the address.
 */
isPortOpen?: boolean
/**
 * Only those for exactly this address, or if there is none, those of the same domain. The one that
 * was used last comes first.
 */
logins: LoginForPage[]
/**
 * When none fits: those at the same host in a network at home, each with its own port. They need a
 * question that shows the address.
 */
sameHost?: LoginForPage[]
similar?: (SimilarLogin | null)
}
/**
 * A Login in the list for a page. It carries no secret.
 */
export interface LoginForPage {
accountId: string
/**
 * The saved address that was compared with the page.
 */
address: string
/**
 * Whether the person may add an address to it.
 */
canAddAddress: boolean
isExact: boolean
itemId: string
/**
 * It was saved with https and the page has no encryption. Nothing may be chosen beforehand.
 */
losesEncryption: boolean
/**
 * How many other people see the Login, and so every address that is added to it.
 */
otherPeople: number
title: string
userName: string
vaultId: string
vaultName: string
}
export interface SimilarLogin {
/**
 * Perhaps the page is a fake. Otherwise it only has the same name somewhere else.
 */
isSuspicious: boolean
login: LoginForPage
}
export interface BrowserRow {
address: (string | null)
guard: ItemEditGuard
item: ListedItem
usedAt: (string | null)
username: (string | null)
}
/**
 * What a form showed when it was opened. An edit builds on this and on nothing else.
 *
 * The number of a version is not enough: two people can both have a version 2. So this names the
 * content itself, which is also the same when the Vault gets a new key or somebody marks the Item.
 */
export interface ItemEditGuard {
contentId: string
itemId: string
vaultId: string
}
export interface ListedItem {
/**
 * The scheme of a card, for its picture.
 */
card?: (CardScheme | null)
category: ItemCategory
deletedAt?: (string | null)
detail?: (ItemDetail | null)
favorite: boolean
itemId: string
status: ItemProjectionStatus
/**
 * What can be copied from it. The values stay here until somebody asks for one.
 */
steps: ItemStep[]
title: string
vaultId: string
/**
 * The host of its website.
 */
website?: (string | null)
}
export interface BrowserVault {
color: VaultColor
icon: (string | null)
itemCount: number
name: string
people: number
role: VaultRole
shortForm: (string | null)
unconfirmedKeyId: (string | null)
vaultId: string
vaultType: VaultProjectionType
}
/**
 * Ordinary callers can edit the Login fields shown in the UI, never its credentials or its earlier
 * passwords.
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
export interface CustomField {
id: string
label: string
type: CustomFieldKind
value: string
}
export interface PublicPasskey {
algorithm: number
createdAt: string
credentialId: string
lastUsedAt?: (string | null)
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
pin?: (string | null)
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
identityCardNumber?: (string | null)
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
 * Ordinary callers can edit the Login fields shown in the UI, never its credentials or its earlier
 * passwords.
 */
export interface EditableLoginItemData {
customFields?: CustomField[]
note?: (string | null)
notes?: (string | null)
password?: (string | null)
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
export interface NewPassword {
password: string
/**
 * With everything that the request left out.
 */
recipe: ({
digits: boolean
length: number
symbols: boolean
type: "characters"
} | {
count: number
language: WordLanguage
type: "words"
})
strength: NewPasswordStrength
}
/**
 * A password that Bittery made lately and somebody took along. It is on this Device only.
 */
export interface MadePassword {
password: string
/**
 * When somebody took it along last.
 */
usedAt: string
/**
 * The Item that still has its old password. The website may have this one already, so the person has
 * to save it.
 */
waitsFor?: (string | null)
website?: (string | null)
}
/**
 * One form of a page where somebody showed the fields for a Login. Only places, never what was in them.
 */
export interface ShownForm {
/**
 * What it looked like, in the words of the host. When it looks different, the places mean nothing.
 */
form: string
password: (number | null)
/**
 * Which field it is, counted from the top.
 */
userName: (number | null)
}
export interface ServerSignIn {
accountId: string
itemId: string
website: string
}
/**
 * The Logins for exactly this server, and what goes by itself.
 */
export interface ServerLogins {
/**
 * The one that was used last comes first.
 */
logins: LoginForPage[]
/**
 * One of them, if the person wants to be signed in with it here by itself.
 */
own?: (ServerSignIn | null)
/**
 * Where a new one would go. `None` when the person may write nowhere.
 */
place?: (VaultPlace | null)
}
export interface VaultPlace {
accountId: string
vaultId: string
}
/**
 * One value that goes into a page.
 */
export interface FilledValue {
text: string
value: PageValue
}
/**
 * What one line says about the others. An empty text means that there is no guess any more. A line that
 * is not named here has nothing to do with what was written. Nothing takes the place of what somebody
 * wrote themselves.
 */
export interface ItemSuggestions {
firstName?: (string | null)
lastName?: (string | null)
/**
 * Also for a login whose title is a website. It then takes the place of that title, but only once
 * somebody has left the line.
 */
title?: (string | null)
/**
 * The addresses that somebody signs in with most.
 */
usernames: string[]
website?: (string | null)
}
/**
 * What a link or a QR code for one-time codes says.
 */
export interface TotpSetup {
accountName?: (string | null)
algorithm: TotpAlgorithm
digits: TotpDigits
issuer?: (string | null)
period: number
secret: string
}
export interface SavePlace {
color: VaultColor
guard: (ItemEditGuard | null)
icon: (string | null)
shared: boolean
title: string
userName: string
vaultId: string
vaultName: string
}
export interface BrowserPasskeyChoice {
accountId: string
credentialId: (string | null)
place: SavePlace
}
/**
 * What the website gets. All of it is public.
 */
export interface CreatedPasskey {
attestationObject: string
authenticatorData: string
clientDataJson: string
credentialId: string
/**
 * As a SubjectPublicKeyInfo. The algorithm is always ES256.
 */
publicKey: string
transports: string[]
}
export interface PasskeyAssertion {
authenticatorData: string
clientDataJson: string
credentialId: string
signature: string
userHandle: string
}
/**
 * What became of one person and one Vault.
 */
export interface GivenAccess {
/**
 * `null` when the person has the Vault now.
 */
refused: (RuntimeErrorCode | null)
userId: string
vaultId: string
}
/**
 * Eight words for the key of somebody. The words of both languages stand for the same key, because the
 * two people may use the app in different ones.
 */
export interface KeyWords {
de: string[]
en: string[]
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
export interface TeamPageData {
invitations: TeamPageInvitation[]
/**
 * The newest first. Empty for somebody who does not manage the Team.
 */
lockedAccounts: TeamPageLockedAccount[]
members: TeamPageMember[]
team: (TeamPageDetails | null)
user: TeamPageUser
}
export interface TeamPageInvitation {
createdAt: string
email: string
expiresAt: string
id: string
invitedBy: string
role: TeamRole
status: InvitationStatus
/**
 * What the person shall get, of the Vaults that the reader manages.
 */
vaults: NamedVaultAccess[]
}
/**
 * The same with the name of the Vault. A list has only those that this User manages.
 */
export interface NamedVaultAccess {
name: string
role: VaultRole
vaultId: string
}
/**
 * Somebody whose Account this Team has locked. They are not in it any more.
 */
export interface TeamPageLockedAccount {
email: string
lockedAt: string
lockedBy: string
name: string
userId: string
}
export interface TeamPageMember {
/**
 * This Team invited the person who made the Account, so removing them may lock it as well.
 */
canBeLocked: boolean
email: string
joinedAt: string
name: string
role: TeamRole
userId: string
/**
 * What this person waits for, of the Vaults that the reader manages.
 */
waitingVaults: NamedVaultAccess[]
}
export interface TeamPageDetails {
createdAt: string
id: string
imageUrl: (string | null)
/**
 * Who invited the reader, as long as that person is in the Team.
 */
invitedBy: (string | null)
name: string
updatedAt: string
userRole: TeamRole
/**
 * How many Vaults the reader still waits for. Somebody who manages them has to give them.
 */
waitingVaultCount: number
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
/**
 * When the person last showed that they have their Emergency Kit. A new key removes it.
 */
kitCheckedAt?: (string | null)
passwordChangedAt: string
/**
 * Absent without a Recovery Key.
 */
recoveryKeyCreatedAt?: (string | null)
role: TeamRole
}
/**
 * What stands on an Emergency Kit. A sheet for one new key has only that one.
 */
export interface EmergencyKit {
email: string
recoveryKey?: (string | null)
secretKey?: (string | null)
serverUrl: string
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
devices: TeamMemberDevice[]
shareLinks: TeamMemberShareLink[]
userId: string
vaults: TeamMemberVaultAccess[]
}
export interface TeamMemberDevice {
browserName: (string | null)
deviceName: (string | null)
id: string
lastActiveAt: string
osName: (string | null)
}
export interface TeamMemberShareLink {
accessCount: number
/**
 * Whom the link is for, or `None` for everybody who has it.
 */
allowedEmail: (string | null)
expiresAt: string
id: string
isExpired: boolean
status: ShareLinkStatus
}
export interface TeamMemberVaultAccess {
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
result: TeamEventResult
source: EventSource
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
export interface BackupStatus {
enabled: boolean
externalDatabase: boolean
externalSecrets: boolean
externalStorage: boolean
failed: boolean
lastBackup: (string | null)
stale: boolean
}
/**
 * Everything in some Vaults in the clear.
 */
export interface VaultExport {
items: VaultExportItem[]
vaults: VaultProjection[]
}
export interface VaultExportItem {
attachments?: AttachmentProjection[]
createdAt: string
data: ItemDraft
favorite: boolean
itemId: string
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
/**
 * One Vault as an Items reader needs it: enough to label it and to know what may be written.
 */
export interface VaultProjection {
color: VaultColor
icon?: (string | null)
imageUrl?: (string | null)
/**
 * It was made here, and the Server has not confirmed it yet. Items can go into it, and they wait as well.
 * Whatever needs the Server, such as other people in it, needs a connection first.
 */
isWaiting?: boolean
/**
 * Somebody lost access since the last new key. Owners and admins can replace it.
 */
keyRotationDue: boolean
/**
 * Everybody who can open the Vault, in the order they joined. It is empty for a moment after
 * this person made the Vault.
 */
members: VaultMemberProjection[]
name: string
/**
 * This Account's membership in the Vault. A host derives "may I write an Item here"
 * from it (anything but `ReadOnly`), and the manage affordances an Owner or Admin has
 * and a Member does not. The first slice's narrower create rule filters on the Vault
 * type as well.
 */
role: ("owner" | "admin" | "member" | "read-only")
/**
 * The short form of a customer, for example. Two Vaults may have the same one.
 */
shortForm?: (string | null)
/**
 * Set while the Vault has a key that Core could not check. The Vault can be read, and
 * nothing is saved or shared in it until `ConfirmVaultKey` names this key.
 */
unconfirmedKeyId?: (string | null)
/**
 * Why the person is asked about that key. The request is the same for both.
 */
unconfirmedKeyReason?: (UnconfirmedKeyReason | null)
vaultId: string
vaultType: VaultProjectionType
}
/**
 * Somebody who can open a Vault.
 */
export interface VaultMemberProjection {
email: string
/**
 * The Server lists them, and the person has not said on this Device that they belong here. The Vault
 * gets no new key until `ConfirmVaultMembers` names them.
 */
isUnconfirmed?: boolean
/**
 * This is the person who looks at it.
 */
isYou: boolean
name: string
role: VaultRole
userId: string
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
/**
 * Behind the address of the sign of a website: `<server_url>/favicon/<host>?k=<picture_key>`. It
 * opens pictures and nothing else. Absent where a cookie does it. Nobody asks for one while
 * `AccountStatus::hides_website_icons` is set.
 */
pictureKey?: (string | null)
secretKeyHint: string
/**
 * Without its secret part, so that it can be shown.
 */
serverUrl: string
teamAvatarUrl: (string | null)
teamName: (string | null)
/**
 * This Server has no public Web origin for Invitations or sharing.
 */
usesDesktopServer?: (boolean | null)
}
/**
 * What stands on an Emergency Kit. A sheet for one new key has only that one.
 */
export interface EmergencyKit1 {
email: string
recoveryKey?: (string | null)
secretKey?: (string | null)
serverUrl: string
}
export interface ImportVault {
files: ImportAttachment[]
id: string
items: ImportItemDraft[]
name: string
nameCode: (ImportVaultName | null)
}
export interface ImportAttachment {
contentType: string
item: number
name: string
source: ImportFileSource
}
/**
 * One plaintext Import draft. The host supplies only category data and Favorite; Rust owns the
 * final Item identity, ciphertext, and immutable batch request.
 */
export interface ImportItemDraft {
draft: ItemDraft
favorite: boolean
/**
 * Signing material from a Bittery archive stays sealed until Core accepts this Item.
 */
sealedPasskeys?: (string | null)
}
export interface ImportWarning {
code: ImportWarningCode
params: {
[k: string]: string
}
}
/**
 * A new share link. `share_url` opens the shared Item, and no other copy of it exists.
 */
export interface CreatedShareLink {
expiresAt: string
shareUrl: string
}
export interface ShareLinkSummary {
accessCount: number
accessMode: ShareLinkAccessMode
/**
 * Whom an email-restricted link is for. Once this person has opened it, `access_count` is above 0.
 */
allowedEmail: (string | null)
createdAt: string
expiresAt: string
id: string
isOneTimeUse: boolean
status: ShareLinkStatus
}
/**
 * The best hits come first everywhere, and among equals what was used last.
 */
export interface ItemSearchResult {
deleted: ListedItem[]
/**
 * Everywhere else.
 */
elsewhere: ItemHit[]
elsewhereCount: number
/**
 * In the Vault that somebody looks at.
 */
here: ItemHit[]
hereCount: number
/**
 * The Vaults and tags are probably what somebody means, so they stand above the Items.
 */
isPlaceMeant: boolean
/**
 * What shall be bright in the hits: the query without the short form of a Vault.
 */
marked: string
/**
 * Names that are a slip of the finger away, if there is nothing else.
 */
near: ListedItem[]
tags: string[]
vaults: VaultHit[]
}
export interface ItemHit {
item: ListedItem
/**
 * Why it is one, if not even its name says so.
 */
reason?: (HitReason | null)
}
/**
 * The place in the notes of an Item where the words stand. Longer numbers are dots: a list shows no door
 * code. A secure note is found without one.
 */
export interface HitReason {
after: string
before: string
found: string
}
export interface VaultHit {
/**
 * Somebody has typed its short form.
 */
isNamed: boolean
itemCount: number
vaultId: string
}
export interface FormDraft {
/**
 * As the host has kept it.
 */
content: string
place: DraftPlace
/**
 * The Vault that somebody has chosen in the form.
 */
vaultId: string
}
/**
 * A Login that a person can choose, with a passkey of it or as the place for a new one.
 */
export interface PasskeyChoice {
accountId: string
/**
 * Absent for a place.
 */
credentialId?: (string | null)
/**
 * Absent when it would be a new Login.
 */
itemId?: (string | null)
title: string
userName: string
vaultId: string
vaultName: string
}
/**
 * An open link that this person made, with what only this Device can say about its Item.
 */
export interface OwnShareLink {
/**
 * Absent while the Item is not here yet.
 */
item?: (SharedItemName | null)
itemId: string
link: ShareLinkSummary
}
export interface SharedItemName {
title: string
vaultId: string
vaultName: string
}
export interface ShareAccessLog {
accessedAt: string
accessedByEmail: (string | null)
id: string
success: boolean
/**
 * Refusals for the same reason within an hour are one entry. This says how many they were.
 */
tries: number
}
export interface RuntimeError {
code: RuntimeErrorCode
message: string
teamPageProblem?: (TeamPageProblem | null)
}
export interface TeamPageProblem {
code: ErrorCode
/**
 * Of all files of one person, with `FILE_LIMIT_REACHED`.
 */
limitMegabytes?: (number | null)
message: string
requestId: string
retryAfterSeconds: (number | null)
retryable: boolean
status: number
}
export interface TravelModeProjection {
accountId: string
/**
 * Nothing says which Vaults are missing, or how many.
 */
isOn: boolean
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
color: VaultColor
icon?: (string | null)
imageUrl?: (string | null)
members: VaultMemberProjection[]
name: string
role: VaultRole
shortForm?: (string | null)
vaultId: string
vaultType: VaultProjectionType
}
export interface ItemsProjection {
accountId: string
/**
 * Who could see passwords that still count. The one who left last comes first.
 */
formerMembers?: FormerMember[]
items: ItemProjection[]
lastUsed: LastUsed
leakCheck?: LeakCheck
/**
 * The colour that a new Vault gets when nobody chooses one: the one that is used least.
 */
nextVaultColor: ("teal" | "blue" | "green" | "ochre" | "orange" | "red" | "pink" | "gray")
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
 * The Vaults these Items live in, and who is in them.
 */
vaults: VaultProjection[]
}
/**
 * Somebody who lost access to Vaults that this person manages. They could see these passwords. Whether
 * they looked at one or copied it, nobody knows.
 */
export interface FormerMember {
/**
 * How many were changed since then or ticked off.
 */
handled: number
/**
 * The name at the time when the access ended.
 */
name: string
/**
 * What still opens something. A changed password leaves the list by itself.
 */
passwords: SeenPassword[]
userId: string
/**
 * The last one first.
 */
vaults: EndedAccess[]
}
export interface SeenPassword {
itemId: string
/**
 * The person could not see this Item, but this one, which had the same password.
 */
sameAs?: (string | null)
}
export interface EndedAccess {
endedAt: string
vaultId: string
}
export interface ItemProjection {
accountId: string
attachments?: AttachmentProjection[]
changedBy: ItemAuthor
createdAt: string
data: PublicItemDraft
deletedAt?: (string | null)
duplicateSourceGuard?: (ItemDuplicateGuard | null)
editGuard?: (ItemEditGuard | null)
favorite: boolean
/**
 * It makes one-time codes. `data` lacks their key, and `ItemTotp` answers with a code.
 */
hasTotp?: boolean
itemId: string
/**
 * Two people changed this Item. The entry shows the version of the Server, and this one of the
 * person waits until they say which counts.
 */
ownVersion?: (OwnVersion | null)
status: ItemProjectionStatus
/**
 * Only for a change that was not saved. It is then about this change and not about an Item.
 */
unsaved?: (UnsavedMark | null)
/**
 * When it was changed last, and by whom.
 */
updatedAt: string
vaultId: string
}
/**
 * Selection evidence for same-Vault Duplicate. This names either one confirmed Item version
 * or one exact locally accepted encrypted overlay, never a synthetic confirmed authority row.
 */
export interface ItemDuplicateGuard {
accountId: string
incarnationId: string
lockEpoch: string
source: DuplicateSourceGuard
sourceItemId: string
vaultId: string
}
/**
 * What this person wrote at the same time as somebody else.
 */
export interface OwnVersion {
changedAt: string
data: PublicItemDraft
/**
 * The names of the fields that say something else than the entry. There is at least one, and it may
 * be the key that `data` lacks.
 */
differs: string[]
/**
 * It makes one-time codes. `data` lacks their key, like the entry.
 */
hasTotp?: boolean
operationId: string
}
/**
 * Which change was not saved, and why.
 */
export interface UnsavedMark {
/**
 * How many Items belong to this change. A decision about it is one about all of them.
 */
itemCount: number
operationId: string
rejectionCode: string
}
/**
 * When this person used something on this Device, in the spelling of the other dates. Nobody else
 * learns it, and another Device has its own.
 */
export interface LastUsed {
/**
 * By Item. One that was never used here is not in it.
 */
items: {
[k: string]: string
}
/**
 * By Vault: when it was opened, or when an Item in it was used, whichever is later.
 */
vaults: {
[k: string]: string
}
}
/**
 * Absent while the check is off.
 */
export interface LeakCheck {
/**
 * When the last answer came.
 */
checkedAt?: (string | null)
isOn: boolean
/**
 * By Item.
 */
leaked: string[]
/**
 * Items whose password has no answer yet, whatever the reason is.
 */
unchecked: string[]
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
 * The person is asked at the Item which version counts. See `ItemProjection::own_version`.
 */
isQuestion: boolean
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
 * Any later frame of an `Items` observation. It names only what is different from the frame before:
 * with many Vaults and people those are large, and a copied password changes no Item.
 */
export interface ItemsUpdate {
accountId: string
formerMembers?: (FormerMember[] | null)
items?: (ItemProjection[] | null)
lastUsed?: (LastUsed | null)
leakCheck?: (LeakCheck1 | null)
nextVaultColor?: (VaultColor | null)
replicaRevision: string
unreadable?: (UnreadableItem[] | null)
unsaved?: (UnsavedChange[] | null)
vaults?: (VaultProjection[] | null)
}
/**
 * Which passwords are in a known data leak. A Login with a password that stands in neither list was
 * checked and is in none.
 */
export interface LeakCheck1 {
/**
 * When the last answer came.
 */
checkedAt?: (string | null)
isOn: boolean
/**
 * By Item.
 */
leaked: string[]
/**
 * Items whose password has no answer yet, whatever the reason is.
 */
unchecked: string[]
}
/**
 * Every frame has the whole list. Its rows keep their order while somebody observes it, although they
 * use and change Items meanwhile.
 */
export interface ItemListProjection {
accountId: string
sections: ItemSection[]
/**
 * The one that was asked for, or the one that suits this many Items and Vaults.
 */
sorting: ("byVault" | "byUse" | "byName" | "byChange")
/**
 * Items here that no key of this Device opens.
 */
unreadable: number
/**
 * How many of the sections, sorted by Vault, have something that was used here.
 */
usedSections: number
}
export interface ItemSection {
/**
 * Absent when the list is too short for headings.
 */
heading?: (ItemHeading | null)
items: ListedItem[]
}
/**
 * The ways into the list.
 */
export interface ItemPlacesProjection {
accountId: string
itemCount: number
nextVaultColor: VaultColor
/**
 * The ones that were used here, the last one first.
 */
recentVaultIds: string[]
/**
 * The most used first.
 */
tags: TagLook[]
/**
 * Changes that the Server refused, until the person has decided about them. Also those that no list
 * shows, such as a change in a Vault that is gone.
 */
unsaved?: UnsavedChange[]
/**
 * In the order in which people look for them.
 */
vaults: VaultProjection[]
}
/**
 * A tag and which of the ten colours it has. The same tag has the same colour on every Device.
 */
export interface TagLook {
color: number
name: string
}
/**
 * The one Item that is open. Without an `item` it is gone, or somebody may not see it any more.
 */
export interface OpenItemProjection {
accountId: string
item?: (OpenedItem | null)
}
export interface OpenedItem {
content: ItemProjection
listed: ListedItem1
}
/**
 * The same as in its row.
 */
export interface ListedItem1 {
/**
 * The scheme of a card, for its picture.
 */
card?: (CardScheme | null)
category: ItemCategory
deletedAt?: (string | null)
detail?: (ItemDetail | null)
favorite: boolean
itemId: string
status: ItemProjectionStatus
/**
 * What can be copied from it. The values stay here until somebody asks for one.
 */
steps: ItemStep[]
title: string
vaultId: string
/**
 * The host of its website.
 */
website?: (string | null)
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
/**
 * Device-wide readiness for a local Server move. Only an explicit zero permits moving.
 * Omit the count if an Account cannot be checked or Travel mode is on.
 */
pendingLocalChanges?: (number | null)
revision: string
}
export interface AccountStatus {
access: AccountAccessState
accountId: string
displayIdentity?: (AccountDisplayIdentity | null)
/**
 * The person has turned the icons of websites off on this Device, so the host asks the Server for none.
 */
hidesWebsiteIcons?: boolean
/**
 * Unsent changes that could not be read any more, until the person has seen the notice.
 */
lostChanges?: number
/**
 * Set while the Server does not answer. On a Device that never had anything of the Account also while the
 * Server cannot give it. Until one of the two is clear, its Items are not shown as empty: no answer about
 * them comes at all.
 */
offline?: (OfflineStatus | null)
replicaRevision: string
/**
 * Refused changes that the person still has to decide about. `ItemsProjection` says which.
 */
unsavedChanges?: number
/**
 * Accepted changes that the Server does not have yet. A Sign out loses them, and `unsaved_changes`.
 */
unsentChanges?: number
waitingReason?: (AccountWaitingReason | null)
}
/**
 * A Vault that somebody gets, and their role in it.
 */
export interface VaultAccess {
role: VaultRole
vaultId: string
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
export interface ImportSource {
name: string
size: number
}
/**
 * What somebody typed into a website and sent. A host keeps it for a short time and never stores it.
 */
export interface TypedLogin {
/**
 * Of the page with the fields, from the browser.
 */
address: string
password: string
/**
 * Empty when the page only asked for a password.
 */
userName: string
}
/**
 * Signing in with a passkey that the person chose.
 */
export interface PasskeyUse {
challenge: string
credentialId: string
itemId: string
/**
 * See `NewPasskey::master_password`.
 */
masterPassword: (string | null)
/**
 * See `NewPasskey::origin`.
 */
origin: string
rpId: (string | null)
}
/**
 * What a website or an app wants a new passkey for. Bytes are base64url without padding, as WebAuthn
 * spells them.
 */
export interface NewPasskey {
challenge: string
/**
 * The passkeys that the website knows already. With one of them here nothing is created.
 */
excluded: string[]
/**
 * From somebody who just typed it. Only then the website hears that the person was verified.
 */
masterPassword: (string | null)
/**
 * Where it was asked for. The host takes it from the browser or the system, never from the page.
 */
origin: string
place: PasskeyPlace
/**
 * Absent when the website means its own host.
 */
rpId: (string | null)
rpName: string
userDisplayName: string
userId: string
userName: string
}
export interface CreateShareDraft {
accessMode: ShareLinkAccessMode
/**
 * Whom an email-restricted link is for. Everybody else gets a link of their own.
 */
allowedEmail?: (string | null)
expiresIn: ShareExpiration
/**
 * Whoever opens the link can then make one-time codes for good. An Authenticator has nothing
 * else to share.
 */
includeOneTimeSecret: boolean
isOneTimeUse: boolean
/**
 * Everybody with the link then sees the name of the Account before opening it.
 */
showSenderName: boolean
}
export interface ImportUpload {
claimedIds: string[]
deflated: boolean
isShared: boolean
retry: boolean
size: number
}
/**
 * Only Chrome supplies this identity. The URL beyond the origin stays in the browser.
 */
export interface BrowserPage {
documentId: string
frameId: number
origin: string
tabId: number
}
