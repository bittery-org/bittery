/**
 * The platform-neutral host binding: typed calls over the generated protocol, and stores
 * over the generated projections. Everything a host needs above the wire lives here, so a
 * Worker, a Tauri bridge, and an MV3 port differ only in the {@link RuntimeTransport} they
 * supply. Nothing in this entrypoint imports React.
 */

import type {
	AccountsRequest,
	AccountUnlockResult,
	CreatedPasskey,
	CreateShareDraft,
	DesktopAppAccount,
	FilledValue,
	FormDraft,
	ItemDraftField,
	ItemSuggestions,
	ItemsProjection,
	LocalDataAccount,
	LoginsForPage,
	MadePassword,
	NewPasskey,
	ObservationRequest,
	OperationsProjection,
	PasskeyAssertion,
	PasskeyChoice,
	PasskeyUse,
	RuntimeOutcome,
	RuntimeRequest,
	RuntimeResponse,
	RuntimeStatusProjection,
	SealedAccounts,
	SealedUnlockKey,
	ServerLogins,
	ServerSignIn,
	ShownForm,
	TotpSetup,
	TravelModeProjection,
	UnlockKeyRequest,
	VaultAccess,
	VaultExport,
	WhatToSave,
	WordLanguage,
	WritableVaultCatalogProjection,
} from "../../generated/runtime-protocol/contract";
import {
	ObservationRegistry,
	type ObservationRegistryOptions,
	type Schedule,
} from "./registry";
import {
	type ActiveAccountStorage,
	createMemoryActiveAccountStorage,
	RuntimeSession,
	type RuntimeSessionSnapshot,
} from "./session";
import type { RuntimeStore, Subscribable } from "./store";
import {
	ItemDraftRefused,
	RuntimeRequestError,
	type RuntimeTransport,
} from "./transport";

export type {
	AccountsRequest,
	Address,
	AuthenticatorItemData,
	BiometricHardware,
	CreatedPasskey,
	CreateVaultType,
	CreditCardItemData,
	DesktopAppAccount,
	DuplicateSourceGuard,
	EditableItemDraft,
	EditableLoginItemData,
	FilledValue,
	FormDraft,
	FromDesktopApp,
	IdentityItemData,
	ImportItemDraft,
	ItemAuthor,
	ItemDraft,
	ItemDraftField,
	ItemDuplicateGuard,
	ItemEditGuard,
	ItemProjection,
	ItemSuggestions,
	LocalDataAccount,
	LoginForPage,
	LoginItemData,
	LoginsForPage,
	MadePassword,
	OperationProjection,
	OperationsProjection,
	PageValue,
	Passkey,
	PasskeyAssertion,
	PasskeyChoice,
	PasskeyStatus,
	PasskeyStatusReason,
	PasswordHistoryEntry,
	PhoneNumber,
	PublicItemDraft,
	PublicLoginItemData,
	PublicPasskey,
	SealedAccounts,
	SealedUnlockKey,
	SecureNoteItemData,
	ServerLogins,
	ServerSignIn,
	ShareAccessLog,
	ShareLinkSummary,
	ShownForm,
	ToDesktopApp,
	TotpAlgorithm,
	TotpDigits,
	TotpSetup,
	UnlockKeyRequest,
	VaultAccess,
	VaultColor,
	VaultExport,
	VaultExportItem,
	VaultMemberProjection,
	WhatToSave,
	WordLanguage,
	WritableVaultCatalogProjection,
	WritableVaultProjection,
} from "../../generated/runtime-protocol/contract";

export { DEFAULT_RELEASE_GRACE_MS, type Schedule } from "./registry";
export {
	ACTIVE_ACCOUNT_STORAGE_KEY,
	type ActiveAccountStorage,
	createMemoryActiveAccountStorage,
	createWebActiveAccountStorage,
	deriveSession,
	LOADING_SESSION,
	RuntimeSession,
	type RuntimeSessionSnapshot,
	type RuntimeSessionState,
	reconcileAccount,
	type WebStorageLike,
} from "./session";
export {
	IDLE_SNAPSHOT,
	type RuntimeSnapshot,
	type RuntimeStore,
	type Subscribable,
} from "./store";
export {
	ItemDraftRefused,
	RuntimeRequestError,
	type RuntimeTransport,
	transportErrorCode,
} from "./transport";

export type RuntimeSignedIn = Omit<
	Extract<RuntimeResponse, { type: "signedIn" }>,
	"type"
>;
export type RuntimeDeviceRecheck = Omit<
	Extract<RuntimeResponse, { type: "deviceRechecked" }>,
	"type"
>;
export type RuntimeAccessChanged = Omit<
	Extract<RuntimeResponse, { type: "accessChanged" }>,
	"type"
>;
export type RuntimeBiometricAvailability = Pick<
	Extract<RuntimeResponse, { type: "biometricAvailability" }>,
	"hardware" | "accounts"
>;
export type RuntimeBiometricUnlock = Extract<
	RuntimeResponse,
	{ type: "biometricUnlock" }
>["accounts"][number];
export type RuntimeAccepted = Omit<
	Extract<RuntimeResponse, { type: "accepted" }>,
	"type"
>;
/** Not saved means that the Item says something else by now than the form showed. */
export type RuntimeItemEdit = Extract<
	RuntimeResponse,
	{ type: "accepted" | "itemEditNotSaved" }
>;
export type DeleteAccountInput = Omit<
	Extract<RuntimeRequest, { type: "deleteAccount" }>,
	"type"
>;
export type RuntimeAccountDeletion = Extract<
	RuntimeResponse,
	{ type: "accountDeletion" }
>["outcome"];
export type SignInInput = Omit<
	Extract<RuntimeRequest, { type: "signIn" }>,
	"type"
>;
/** The two keys of the Emergency Kit. Core answers with them only once. */
export type RuntimeSignupKit = Omit<
	Extract<RuntimeResponse, { type: "signupPrepared" }>,
	"type"
>;
export type CompleteSignupInput = Omit<
	Extract<RuntimeRequest, { type: "completeSignup" }>,
	"type"
>;
/** `accountId: null`: the Account exists, but this Device could not open it. */
export type RuntimeSignupCompleted = Omit<
	Extract<RuntimeResponse, { type: "signupCompleted" }>,
	"type"
>;
export type SendRecoveryCodeInput = Omit<
	Extract<RuntimeRequest, { type: "sendRecoveryCode" }>,
	"type"
>;
export type VerifyRecoveryInput = Omit<
	Extract<RuntimeRequest, { type: "verifyRecovery" }>,
	"type"
>;
export type RecoverAccountInput = Omit<
	Extract<RuntimeRequest, { type: "recoverAccount" }>,
	"type"
>;
/** `accountId: null`: the Account has the new credentials, but this Device could not open it. */
export type RuntimeAccountRecovery = Omit<
	Extract<RuntimeResponse, { type: "accountRecovered" }>,
	"type"
>;
export type PrepareAccountKeyInput = Omit<
	Extract<RuntimeRequest, { type: "prepareAccountKey" }>,
	"type"
>;
export type PrepareEmailChangeInput = Omit<
	Extract<RuntimeRequest, { type: "prepareEmailChange" }>,
	"type"
>;
export type ChangeCredentialsInput = Omit<
	Extract<RuntimeRequest, { type: "changeCredentials" }>,
	"type"
>;
/** `unlocked: false`: the change is made, but this Device could not open the Account with it. */
export type RuntimeCredentialChange = Extract<
	RuntimeResponse,
	{
		type: "credentialsChanged";
	}
>;
/** `confirmed` is the only answer after which the Server is known to hold what was asked for. */
export type RuntimeTravelModeChange = Extract<
	RuntimeResponse,
	{ type: "travelMode" }
>["result"];
export type QuickUnlockInput = Omit<
	Extract<RuntimeRequest, { type: "quickUnlock" }>,
	"type"
>;
export type CreateItemInput = Omit<
	Extract<RuntimeRequest, { type: "createItem" }>,
	"type"
>;
export type UpdateItemInput = Omit<
	Extract<RuntimeRequest, { type: "updateItem" }>,
	"type"
>;
export type DuplicateItemInput = Omit<
	Extract<RuntimeRequest, { type: "duplicateItem" }>,
	"type"
>;
export type CreateVaultInput = Omit<
	Extract<RuntimeRequest, { type: "createVault" }>,
	"type"
>;
/** A new name, icon, short form or colour, accepted on this Device and sent when the Server can be reached. */
export type UpdateVaultInput = Omit<
	Extract<RuntimeRequest, { type: "updateVault" }>,
	"type"
>;
export type DeleteVaultInput = Omit<
	Extract<RuntimeRequest, { type: "deleteVault" }>,
	"type"
>;
export type ConvertVaultTypeInput = Omit<
	Extract<RuntimeRequest, { type: "convertVaultType" }>,
	"type"
>;
/** `file: null` removes the picture. */
export type SetVaultImageInput = {
	accountId: string;
	vaultId: string;
	file: Blob | null;
};
/** `file: null` removes the picture. */
export type SetTeamImageInput = {
	accountId: string;
	teamId: string;
	file: Blob | null;
};
export type RuntimeVaultCreationAccepted = Omit<
	Extract<RuntimeResponse, { type: "vaultCreationAccepted" }>,
	"type"
>;
export type SetItemFavoriteInput = Omit<
	Extract<RuntimeRequest, { type: "setItemFavorite" }>,
	"type"
>;
export type TrashItemInput = Omit<
	Extract<RuntimeRequest, { type: "trashItem" }>,
	"type"
>;
export type RestoreItemInput = Omit<
	Extract<RuntimeRequest, { type: "restoreItem" }>,
	"type"
>;
export type MoveItemInput = Omit<
	Extract<RuntimeRequest, { type: "moveItem" }>,
	"type"
>;
export type MoveItemToAccountInput = Omit<
	Extract<RuntimeRequest, { type: "moveItemToAccount" }>,
	"type"
>;
export type PermanentlyDeleteItemInput = Omit<
	Extract<RuntimeRequest, { type: "permanentlyDeleteItem" }>,
	"type"
>;
/**
 * One ordered, all-or-nothing Import batch of at most 200 plaintext drafts. The host supplies
 * category data and Favorite only; Rust mints every Item ID and owns the ciphertext.
 */
export type ImportItemsInput = Omit<
	Extract<RuntimeRequest, { type: "importItems" }>,
	"type"
>;
/**
 * The durable acceptance of one batch, including the Item IDs Rust minted in accepted order. It
 * is not the applied outcome: the batch is durable, and its authority arrives by reconciliation.
 */
export type RuntimeImportBatchAccepted = Omit<
	Extract<RuntimeResponse, { type: "importBatchAccepted" }>,
	"type"
>;
/** A change that the Server refused becomes new Items in the named Vault. */
export type SaveUnsavedChangeInput = Omit<
	Extract<RuntimeRequest, { type: "saveUnsavedChange" }>,
	"type"
>;
export type DismissUnsavedChangeInput = Omit<
	Extract<RuntimeRequest, { type: "dismissUnsavedChange" }>,
	"type"
>;
export type ListItemShareLinksInput = Omit<
	Extract<RuntimeRequest, { type: "listItemShareLinks" }>,
	"type"
>;
export type RuntimeTeamPage = Extract<
	RuntimeResponse,
	{ type: "teamPage" }
>["page"];
export type RuntimeDeviceSessions = Extract<
	RuntimeResponse,
	{ type: "deviceSessions" }
>["sessions"];
export type RuntimeDeviceSession = RuntimeDeviceSessions[number];
export type RuntimeDeviceSessionRename = Extract<
	RuntimeResponse,
	{ type: "deviceSessionRenamed" }
>;
export type RuntimeDeviceSessionRevoke = Extract<
	RuntimeResponse,
	{ type: "deviceSessionRevoked" | "currentDeviceSessionRevokeRefused" }
>;
/** The current Team and its members. */
export type RuntimeTeamAdmin = Extract<
	RuntimeResponse,
	{ type: "teamAdmin" }
>["admin"];
/** One member of the current Team's access inventory. */
export type RuntimeTeamMemberAccess = Extract<
	RuntimeResponse,
	{ type: "teamMemberAccess" }
>["access"];
/** Typed audit filters; Core validates them and owns the Server query and its cursors. */
export type RuntimeAuditLogQuery = Extract<
	RuntimeRequest,
	{ type: "readAuditLog" }
>["query"];
export type RuntimeAuditLog = Extract<
	RuntimeResponse,
	{ type: "auditLog" }
>["log"];
export type RuntimeAuditLogEvent = RuntimeAuditLog["events"][number];
export type RuntimeTestMailOutcome = Extract<
	RuntimeResponse,
	{ type: "testMail" }
>["outcome"];
/** What goes into a page. */
export interface FilledIn {
	values: FilledValue[];
	/** Something of the Login is still to come, on a page after this one. */
	hasMore: boolean;
}

export type RuntimeServerSearch = Extract<
	RuntimeResponse,
	{ type: "serverSearched" }
>["answer"];
export type RuntimeServerAddress = Omit<
	Extract<RuntimeResponse, { type: "serverAddress" }>,
	"type"
>;
export type RuntimeTeamUpdated = Omit<
	Extract<RuntimeResponse, { type: "teamUpdated" }>,
	"type"
>;
export type RuntimeVaultMemberRoleUpdated = Omit<
	Extract<RuntimeResponse, { type: "vaultMemberRoleUpdated" }>,
	"type"
>;
/** The Server-only fields of the signed-in User; identity itself is `displayIdentity`. */
export type RuntimeCurrentUser = Extract<
	RuntimeResponse,
	{ type: "currentUser" }
>["user"];
/** For each person and Vault what became of it. `refused` is `null` when the person has the Vault now. */
export type GivenAccess = Extract<
	RuntimeResponse,
	{ type: "accessGiven" }
>["results"][number];
/** Eight words for one key, in both languages of the app. */
export type KeyWords = Extract<
	RuntimeResponse,
	{ type: "keyWordsRead" }
>["words"];
export type RuntimeMyTeamInvitations = Extract<
	RuntimeResponse,
	{ type: "myTeamInvitations" }
>["invitations"];
export type RuntimeMyTeamInvitationAccept = Extract<
	RuntimeResponse,
	{
		type:
			| "myTeamInvitationAccepted"
			| "myTeamInvitationAcceptRefreshRequired"
			| "myTeamInvitationUncertain";
	}
>;
export type RuntimeMyTeamInvitationDecline = Extract<
	RuntimeResponse,
	{ type: "myTeamInvitationDeclined" | "myTeamInvitationUncertain" }
>;
export type RuntimeInvitationCreation = Extract<
	RuntimeResponse,
	{ type: "teamInvitationCreated" | "teamInvitationUncertain" }
>;
export type RuntimeInvitationProvision = Extract<
	RuntimeResponse,
	{
		type:
			| "teamInvitationProvisioned"
			| "teamInvitationProvisioningNotRequired"
			| "teamInvitationUncertain";
	}
>;
export type RuntimeInvitationCancel = Extract<
	RuntimeResponse,
	{ type: "teamInvitationCancelled" | "teamInvitationAdminUncertain" }
>;
export type RuntimeInvitationResend = Extract<
	RuntimeResponse,
	{ type: "teamInvitationResent" | "teamInvitationAdminUncertain" }
>;
export type RuntimeMemberRemoval = Extract<
	RuntimeResponse,
	{ type: "memberRemoved" }
>;
export type RuntimeVaultKeyReplacement = Extract<
	RuntimeResponse,
	{ type: "vaultKeyReplaced" | "vaultKeyLeavesUnreadable" }
>;
export type RuntimeItemShareLinks = Omit<
	Extract<RuntimeResponse, { type: "itemShareLinks" }>,
	"type"
>;
/** The open links of this person over all Vaults, with the names of the Items they open. */
export type RuntimeOwnShareLinks = Extract<
	RuntimeResponse,
	{ type: "ownShareLinks" }
>["links"];
export type ListShareAccessLogsInput = Omit<
	Extract<RuntimeRequest, { type: "listShareAccessLogs" }>,
	"type"
>;
export type RuntimeShareAccessLogs = Omit<
	Extract<RuntimeResponse, { type: "shareAccessLogs" }>,
	"type"
>;
export type RevokeShareLinkInput = Omit<
	Extract<RuntimeRequest, { type: "revokeShareLink" }>,
	"type"
>;
export type RuntimeShareLinkRevoked = Omit<
	Extract<RuntimeResponse, { type: "shareLinkRevoked" }>,
	"type"
>;
export type RenameAttachmentInput = Omit<
	Extract<RuntimeRequest, { type: "renameAttachment" }>,
	"type"
>;
export type DeleteAttachmentInput = Omit<
	Extract<RuntimeRequest, { type: "deleteAttachment" }>,
	"type"
>;
export type DownloadAttachmentInput = Omit<
	Extract<RuntimeRequest, { type: "downloadAttachment" }>,
	"type"
>;
export type UploadAttachmentInput = Omit<
	Extract<RuntimeRequest, { type: "uploadAttachment" }>,
	"type" | "fileSize"
>;
export type RuntimeAttachmentRenamed = Omit<
	Extract<RuntimeResponse, { type: "attachmentRenamed" }>,
	"type"
>;
export type RuntimeAttachmentDeleted = Omit<
	Extract<RuntimeResponse, { type: "attachmentDeleted" }>,
	"type"
>;
export type RuntimeAttachmentUploaded = Omit<
	Extract<RuntimeResponse, { type: "attachmentUploaded" }>,
	"type"
>;
export interface CreateShareInput {
	accountId: string;
	itemId: string;
	draft: CreateShareDraft;
}

/** The new link, or why the Server created none. */
export type RuntimeCreatedShare = Extract<
	RuntimeResponse,
	{ type: "shareLinkCreated" | "shareLinkRefused" }
>;

type RuntimeTeardownResponse = Extract<RuntimeResponse, { type: "teardown" }>;

/**
 * The whole scoped teardown outcome, phases included. An `incomplete` teardown is a normal
 * answer, not an error: it names the phases that still hold data so a host can show them and
 * retry the identical scope. Collapsing it to a boolean would hide surviving material.
 *
 * The wire omits an empty phase list; this one is always present, so a caller renders the same
 * expression either way.
 */
export type RuntimeTeardown = Omit<
	RuntimeTeardownResponse,
	"type" | "failures"
> & { readonly failures: NonNullable<RuntimeTeardownResponse["failures"]> };

export interface RuntimeCallOptions {
	signal?: AbortSignal;
}

/** Characters or words. What is left out has the value that suits most people. */
export type PasswordRecipe = Extract<
	RuntimeRequest,
	{ type: "makePassword" }
>["recipe"];

export type NewPassword = Extract<
	RuntimeResponse,
	{ type: "passwordMade" }
>["made"];

/** What stands on an Emergency Kit. A sheet for one new key has only that one. */
export type EmergencyKit = Extract<
	RuntimeRequest,
	{ type: "writeEmergencyKit" }
>["kit"];

export interface RuntimeClient {
	/** Every person gets every Vault. The same request may be sent again after a failure. */
	giveAccess(
		input: Omit<Extract<RuntimeRequest, { type: "giveAccess" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<readonly GivenAccess[]>;
	dismissWaitingVault(
		input: Omit<
			Extract<RuntimeRequest, { type: "dismissWaitingVault" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Nobody who manages these Vaults sees any more what this former Member could see. */
	hideFormerMember(
		input: Omit<Extract<RuntimeRequest, { type: "hideFormerMember" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** The words of a person of the Team, or without a User the own ones. They are only shown. */
	readKeyWords(
		input: Omit<Extract<RuntimeRequest, { type: "readKeyWords" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<KeyWords>;
	leaveTeam(
		input: Omit<Extract<RuntimeRequest, { type: "leaveTeam" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Somebody whose Account this Team has locked can sign in again. */
	unlockAccount(
		input: Omit<Extract<RuntimeRequest, { type: "unlockAccount" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<void>;
	removeTeamMember(
		input: Omit<Extract<RuntimeRequest, { type: "removeTeamMember" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeMemberRemoval>;
	removeVaultMember(
		input: Omit<Extract<RuntimeRequest, { type: "removeVaultMember" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeMemberRemoval>;
	replaceVaultKey(
		input: Omit<Extract<RuntimeRequest, { type: "replaceVaultKey" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeVaultKeyReplacement>;
	confirmVaultKey(
		input: Omit<Extract<RuntimeRequest, { type: "confirmVaultKey" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<void>;
	listMyTeamInvitations(
		input: Omit<
			Extract<RuntimeRequest, { type: "listMyTeamInvitations" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeMyTeamInvitations>;
	acceptMyTeamInvitation(
		input: Omit<
			Extract<RuntimeRequest, { type: "acceptMyTeamInvitation" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeMyTeamInvitationAccept>;
	declineMyTeamInvitation(
		input: Omit<
			Extract<RuntimeRequest, { type: "declineMyTeamInvitation" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeMyTeamInvitationDecline>;
	createTeamInvitation(
		input: Omit<
			Extract<RuntimeRequest, { type: "createTeamInvitation" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeInvitationCreation>;
	/** Replaces the Vaults of an open Invitation. */
	setTeamInvitationVaults(
		input: Omit<
			Extract<RuntimeRequest, { type: "setTeamInvitationVaults" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<void>;
	cancelTeamInvitation(
		input: Omit<
			Extract<RuntimeRequest, { type: "cancelTeamInvitation" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeInvitationCancel>;
	resendTeamInvitation(
		input: Omit<
			Extract<RuntimeRequest, { type: "resendTeamInvitation" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeInvitationResend>;
	readTeamPage(
		input: Omit<Extract<RuntimeRequest, { type: "readTeamPage" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeTeamPage>;
	readCurrentUser(
		input: Omit<Extract<RuntimeRequest, { type: "readCurrentUser" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeCurrentUser>;
	/** 1 to 100 characters. The own name is new at once, and others see it with their next Sync. */
	changeName(
		input: { accountId: string; name: string },
		options?: RuntimeCallOptions,
	): Promise<void>;
	/**
	 * Whether these are the last five characters of the Secret Key. After a right answer
	 * `readCurrentUser` has a new `kitCheckedAt`.
	 */
	checkEmergencyKit(
		input: { accountId: string; lastCharacters: string },
		options?: RuntimeCallOptions,
	): Promise<boolean>;
	/** The text for the QR code of a sheet, and for its file. Needs no Account. */
	writeEmergencyKit(kit: EmergencyKit): Promise<string>;
	/** What a camera or a file found, or `null` when that is no Emergency Kit. */
	readEmergencyKit(text: string): Promise<EmergencyKit | null>;
	/** Works without an Account. The strength follows from how the password was made. */
	makePassword(recipe: PasswordRecipe): Promise<NewPassword>;
	readDeviceSessions(
		input: Omit<
			Extract<RuntimeRequest, { type: "readDeviceSessions" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeDeviceSessions>;
	renameDeviceSession(
		input: Omit<
			Extract<RuntimeRequest, { type: "renameDeviceSession" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeDeviceSessionRename>;
	revokeDeviceSession(
		input: Omit<
			Extract<RuntimeRequest, { type: "revokeDeviceSession" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeDeviceSessionRevoke>;
	readTeamAdmin(
		input: Omit<Extract<RuntimeRequest, { type: "readTeamAdmin" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeTeamAdmin>;
	readTeamMemberAccess(
		input: Omit<
			Extract<RuntimeRequest, { type: "readTeamMemberAccess" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeTeamMemberAccess>;
	readAuditLog(
		input: Omit<Extract<RuntimeRequest, { type: "readAuditLog" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAuditLog>;
	/** Online-only and never queued; offline rejects with `CONNECTION_REQUIRED`. */
	updateTeam(
		input: Omit<Extract<RuntimeRequest, { type: "updateTeam" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeTeamUpdated>;
	/** Whether a Bittery answers at what somebody typed. What it finds goes to every other request. */
	findServer(
		input: Omit<Extract<RuntimeRequest, { type: "findServer" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeServerSearch>;
	/** Online-only. The address has its secret part. */
	readServerAddress(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<RuntimeServerAddress>;
	/** Online-only, and only for administrators of the Server. */
	setShareLinksOpen(
		input: Omit<Extract<RuntimeRequest, { type: "setShareLinksOpen" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Online-only. The Server mails the address of the admin who asks, and says how that went. */
	sendTestMail(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<RuntimeTestMailOutcome>;
	/** Online-only and never queued. */
	setTeamImage(
		input: SetTeamImageInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Online-only and never queued; the Vault's new picture arrives through Sync. */
	setVaultImage(
		input: SetVaultImageInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Online-only and never queued; the Vault's new type arrives through Sync. */
	convertVaultType(
		input: ConvertVaultTypeInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Online-only; the member's changed access reaches their Replica through Sync. */
	updateVaultMemberRole(
		input: Omit<
			Extract<RuntimeRequest, { type: "updateVaultMemberRole" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<RuntimeVaultMemberRoleUpdated>;
	/** Makes a Member an admin of the Team, or an admin a Member. */
	updateTeamMemberRole(
		input: Omit<
			Extract<RuntimeRequest, { type: "updateTeamMemberRole" }>,
			"type"
		>,
		options?: RuntimeCallOptions,
	): Promise<void>;
	signIn(
		input: SignInInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeSignedIn>;
	/** Starts a signup. It replaces an earlier signup or recovery that did not end. */
	prepareSignup(options?: RuntimeCallOptions): Promise<RuntimeSignupKit>;
	/**
	 * Registers the prepared Account and opens it. After any error the prepared keys are gone.
	 * `OUTCOME_UNKNOWN` is the only one after which the Account may exist.
	 */
	completeSignup(
		input: CompleteSignupInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeSignupCompleted>;
	/** Sends the code of a recovery. Nobody learns from it whether there is an Account. */
	sendRecoveryCode(
		input: SendRecoveryCodeInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Whether the emailed code was right. */
	verifyRecovery(
		input: VerifyRecoveryInput,
		options?: RuntimeCallOptions,
	): Promise<boolean>;
	/**
	 * Checks the Recovery Key and answers with the two keys of the new sheet, which count from
	 * `recoverAccount` on. `null` means that this Recovery Key does not open the Account.
	 */
	prepareRecovery(
		recoveryKey: string,
		options?: RuntimeCallOptions,
	): Promise<RuntimeSignupKit | null>;
	/**
	 * Replaces the master password and both keys. After `CONNECTION_REQUIRED`,
	 * `RETRYABLE_TRANSPORT` and `RATE_LIMITED` nothing was changed and the call can be repeated; any
	 * other error ends the recovery. `OUTCOME_UNKNOWN` is the only one after which the credentials may be new.
	 */
	recoverAccount(
		input: RecoverAccountInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccountRecovery>;
	/**
	 * Creates the key that the next change of its kind stores, so that the person can save it first.
	 * Core answers with it only here. `CREDENTIALS_REJECTED` means that the master password is wrong.
	 */
	prepareAccountKey(
		input: PrepareAccountKeyInput,
		options?: RuntimeCallOptions,
	): Promise<string>;
	/** The same, answered as the whole sheet that the person needs from then on. */
	prepareEmergencyKit(
		input: PrepareAccountKeyInput,
		options?: RuntimeCallOptions,
	): Promise<EmergencyKit>;
	/**
	 * Has a code sent to the new address and answers whether the change needs it. A Server without mail
	 * asks for none. `CREDENTIALS_REJECTED` means that the master password is wrong.
	 */
	prepareEmailChange(
		input: PrepareEmailChangeInput,
		options?: RuntimeCallOptions,
	): Promise<boolean>;
	/**
	 * Online only. An error after which the Server may have made the change is one that
	 * `mayHaveBeenApplied` names. The same call can always be repeated.
	 */
	changeCredentials(
		input: ChangeCredentialsInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeCredentialChange>;
	/** Names the Vaults that stay. Everything else goes, also what somebody shares later. */
	enableTravelMode(
		input: { accountId: string; stayingVaultIds: string[] },
		options?: RuntimeCallOptions,
	): Promise<RuntimeTravelModeChange>;
	/** `CREDENTIALS_REJECTED` means that the master password is wrong. */
	disableTravelMode(
		input: { accountId: string; masterPassword: string },
		options?: RuntimeCallOptions,
	): Promise<RuntimeTravelModeChange>;
	/** Forgets a prepared signup, recovery or key. */
	discardAccountSetup(options?: RuntimeCallOptions): Promise<void>;
	/**
	 * Opens an Account with the master password. The Server is asked first. If nobody answers, Core checks
	 * the password on this Device, and `session().offline` says how old the state is that opened. Both
	 * `CREDENTIALS_REJECTED` and `RATE_LIMITED`, with the seconds to wait, can come without a connection.
	 */
	quickUnlock(
		input: QuickUnlockInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeSignedIn>;
	/**
	 * Retires live access but keeps what a password-only unlock needs. Both this and
	 * {@link RuntimeClient.signOut} answer the access state the Device now holds, and an
	 * unknown Account answers `signedOut` rather than failing, so a teardown path never has
	 * to handle an error it cannot act on.
	 */
	lock(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccessChanged>;
	/** Retires access and forgets the Quick Unlock material and Session with it. */
	signOut(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccessChanged>;
	/**
	 * Destroys one named Account on this Device. Irreversible, and never inferred from the
	 * active-Account pointer. An identical retry converges after an `incomplete` outcome.
	 */
	removeAccount(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<RuntimeTeardown>;
	/**
	 * Deletes the Account at the Server and then on this Device. Irreversible and online only. After
	 * `deleted`, `failures` names what may still be on this Device, and
	 * {@link RuntimeClient.removeAccount} repeats that part. After `OUTCOME_UNKNOWN` the same call, or
	 * the next Quick unlock, finds out what happened.
	 */
	deleteAccount(
		input: DeleteAccountInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccountDeletion>;
	/**
	 * Tries one master password on the other Accounts that nobody is opening right now. The ones without a
	 * `failure` are open. Only a password that fits on this Device is sent to the Server of an Account.
	 */
	quickUnlockAccounts(
		input: { accountIds: string[]; masterPassword: string },
		options?: RuntimeCallOptions,
	): Promise<readonly AccountUnlockResult[]>;
	/** What this Device can do, and for which of these Accounts it may happen now. */
	biometricAvailability(
		accountIds: string[],
		options?: RuntimeCallOptions,
	): Promise<RuntimeBiometricAvailability>;
	/** Opens all of these Accounts with one prompt of the system. Never makes or renews a Session. */
	biometricUnlock(
		input: { accountIds: string[]; promptMessage: string },
		options?: RuntimeCallOptions,
	): Promise<readonly RuntimeBiometricUnlock[]>;
	/**
	 * In the browser extension: what the desktop app says about its Accounts, or `null` when it is out of
	 * reach. The answers go to the app. `asker` is the id of the extension.
	 */
	followDesktopApp(
		asker: string,
		accounts: DesktopAppAccount[] | null,
		options?: RuntimeCallOptions,
	): Promise<readonly UnlockKeyRequest[]>;
	/** The same for one Account after a click. */
	requestUnlockKey(
		asker: string,
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<readonly UnlockKeyRequest[]>;
	/** Opens an Account with what the desktop app has answered. */
	/** At the first start. The answer of the app goes into `takeAccounts`, once. */
	requestAccounts(
		input: Omit<Extract<RuntimeRequest, { type: "requestAccounts" }>, "type">,
	): Promise<AccountsRequest>;
	/** Those that were not here yet. They stay locked until the app opens them. */
	takeAccounts(answer: SealedAccounts): Promise<readonly string[]>;
	unlockWithKey(
		answer: SealedUnlockKey,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Needs an open Account to switch on. Answers how it is afterwards. */
	setBiometricEnabled(
		accountId: string,
		enabled: boolean,
		options?: RuntimeCallOptions,
	): Promise<boolean>;
	/** Milliseconds that biometrics last without the master password, for every Account here. */
	masterPasswordReentryPeriod(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<number>;
	setMasterPasswordReentryPeriod(
		periodMs: number,
		options?: RuntimeCallOptions,
	): Promise<number>;
	/** Somebody is using the page. The time until the lock starts again, in every tab. */
	recordActivity(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Milliseconds without activity until the lock, or -1 for never. */
	inactivityTimeout(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<number>;
	setInactivityTimeout(
		accountId: string,
		timeoutMs: number,
		options?: RuntimeCallOptions,
	): Promise<number>;
	/** Decides again what this page may show, by the clock and by what is stored now. */
	recheckDevice(options?: RuntimeCallOptions): Promise<RuntimeDeviceRecheck>;
	/** The browser is online again, so whatever waits for its next attempt goes at once. */
	networkReturned(options?: RuntimeCallOptions): Promise<void>;
	/** What this page speaks. The Server writes its emails in the language that a request names. */
	setLanguage(
		language: WordLanguage,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Destroys every Account and all Runtime state on this Device. Irreversible. */
	wipe(options?: RuntimeCallOptions): Promise<RuntimeTeardown>;
	/** What each Account would lose in a reset. Works while local data cannot be read. */
	inspectLocalData(
		options?: RuntimeCallOptions,
	): Promise<readonly LocalDataAccount[]>;
	/** Deletes the local databases. Resolves only when nothing of them is left. */
	resetLocalData(options?: RuntimeCallOptions): Promise<void>;
	acknowledgeLostChanges(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<void>;
	createVault(
		input: CreateVaultInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeVaultCreationAccepted>;
	updateVault(
		input: UpdateVaultInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	deleteVault(
		input: DeleteVaultInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** Throws `ItemDraftRefused` for a line that cannot be right, as `updateItem` does. */
	createItem(
		input: CreateItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	updateItem(
		input: UpdateItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeItemEdit>;
	/** Throws what `updateItem` would, and saves nothing. Ask before the files of an Item change. */
	checkItemDraft(
		input: Omit<
			UpdateItemInput,
			"itemId" | "removedPasskeys" | "targetVaultId"
		>,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/** What the form of a new Item can fill in by itself, after somebody wrote in one line of it. */
	suggestItemValues(
		input: Omit<Extract<RuntimeRequest, { type: "suggestItemValues" }>, "type">,
	): Promise<ItemSuggestions>;
	/** How many Items of this kind in this Vault have that name already. */
	countTwins(
		input: Omit<Extract<RuntimeRequest, { type: "countTwins" }>, "type">,
	): Promise<number>;
	/**
	 * Keeps what somebody is writing over the next Lock, in memory and sealed. The last one replaces the one
	 * before. `content` is in the words of the host, which gets it back from `readDraft`.
	 */
	keepDraft(
		input: Omit<Extract<RuntimeRequest, { type: "keepDraft" }>, "type">,
	): Promise<void>;
	/** Asked right after an unlock. */
	readDraft(accountId: string): Promise<FormDraft | null>;
	/** Somebody has closed the form, or has saved a new Item with it. */
	dropDraft(accountId: string): Promise<void>;
	/** What goes with this Vault, also what nobody can read here. `items` are those outside the Trash. */
	countVaultItems(
		input: Omit<Extract<RuntimeRequest, { type: "countVaultItems" }>, "type">,
	): Promise<{ items: number; trashed: number }>;
	/** How many passwords a person could see in these Vaults, as `formerMembers` lists them afterwards. */
	countPasswordsSeen(
		input: Omit<
			Extract<RuntimeRequest, { type: "countPasswordsSeen" }>,
			"type"
		>,
	): Promise<number>;
	/** What a link for an authenticator says, or nothing if the text is none. */
	readTotpLink(link: string): Promise<TotpSetup | null>;
	/** The sign that suits a new Vault with this name. */
	suggestVaultIcon(name: string): Promise<string>;
	duplicateItem(
		input: DuplicateItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	setItemFavorite(
		input: SetItemFavoriteInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	/**
	 * Somebody copied a secret of this Item, filled it in, signed in with it or opened its website.
	 * Looking at it does not count. Only this Device remembers it, and nobody has to wait for it.
	 */
	noteItemUsed(accountId: string, itemId: string): Promise<void>;
	/** The Logins that belong to the page at this address, in every open Account. */
	findLogins(
		address: string,
		options?: RuntimeCallOptions,
	): Promise<LoginsForPage>;
	/** What the page at this address has fields for, after a person chose this Login for it. */
	fillIn(
		input: Omit<Extract<RuntimeRequest, { type: "fillIn" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<FilledIn>;
	/**
	 * The page that is there now, after somebody chose a Login in the same `place`. Core decides whether the
	 * next value goes into it. Without `hasMore` there is nothing to wait for any more.
	 */
	fillInNext(
		input: Omit<Extract<RuntimeRequest, { type: "fillInNext" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<FilledIn>;
	/** Whether to ask about what somebody typed into a website, now that `page` is open. */
	findWhatToSave(
		input: Omit<Extract<RuntimeRequest, { type: "findWhatToSave" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<WhatToSave>;
	/** For a server that asks before it shows this page. */
	findServerLogins(
		input: Omit<Extract<RuntimeRequest, { type: "findServerLogins" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<ServerLogins>;
	useServerLogin(
		input: Omit<Extract<RuntimeRequest, { type: "useServerLogin" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<{ values: readonly FilledValue[] }>;
	/** Which Login the server of this page gets by itself from now on, or none. */
	setServerSignIn(
		input: Omit<Extract<RuntimeRequest, { type: "setServerSignIn" }>, "type">,
	): Promise<void>;
	serverSignIns(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<readonly ServerSignIn[]>;
	/** Another password for a Login. The old one stays with it. */
	setLoginPassword(
		input: Omit<Extract<RuntimeRequest, { type: "setLoginPassword" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	/** The Login makes one-time codes from now on. Throws when the link sets up none. */
	setLoginCode(
		input: Omit<Extract<RuntimeRequest, { type: "setLoginCode" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	/** Adds the website of a page to a Login, for everybody who sees it, or takes it back. */
	setLoginAddress(
		input: Omit<Extract<RuntimeRequest, { type: "setLoginAddress" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	/** The passkeys that fit to a website, in every open Account. */
	findPasskeys(
		input: Omit<Extract<RuntimeRequest, { type: "findPasskeys" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<PasskeyChoice[]>;
	/** Where a new passkey for a website could go. */
	findPasskeyPlaces(
		input: Omit<Extract<RuntimeRequest, { type: "findPasskeyPlaces" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<PasskeyChoice[]>;
	usePasskey(
		accountId: string,
		passkey: PasskeyUse,
		options?: RuntimeCallOptions,
	): Promise<PasskeyAssertion>;
	/** Nothing is created, and the answer is null, if the website knows one that is here. */
	createPasskey(
		accountId: string,
		passkey: NewPasskey,
		options?: RuntimeCallOptions,
	): Promise<CreatedPasskey | null>;
	/** Somebody opened a Vault. */
	noteVaultOpened(accountId: string, vaultId: string): Promise<void>;
	/**
	 * Somebody takes a password along that Bittery made, by copying it, filling it in or saving it. It stays
	 * on this Device for 30 days. With `waitsFor` it waits until that Login has another password than now,
	 * and the same password once more without it says that nothing waits any more.
	 */
	noteMadePassword(
		input: Omit<Extract<RuntimeRequest, { type: "noteMadePassword" }>, "type">,
	): Promise<void>;
	/** The last one first, each with the Login that waits for it. */
	madePasswords(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<readonly MadePassword[]>;
	/** Somebody showed which fields of this page are for a Login. Only on this Device. */
	noteShownForm(
		input: Omit<Extract<RuntimeRequest, { type: "noteShownForm" }>, "type">,
	): Promise<void>;
	/** From every open Account. */
	shownForms(
		address: string,
		options?: RuntimeCallOptions,
	): Promise<readonly ShownForm[]>;
	/** Whether `findWhatToSave` stays silent on the website of this page. Only on this Device. */
	setQuietWebsite(
		input: Omit<Extract<RuntimeRequest, { type: "setQuietWebsite" }>, "type">,
	): Promise<void>;
	/** The last one first. */
	quietWebsites(
		accountId: string,
		options?: RuntimeCallOptions,
	): Promise<readonly string[]>;
	/**
	 * Whether Core asks Have I Been Pwned about the passwords on this Device. Ask the person first: the
	 * service gets five characters of a hash and sees the address of the Device.
	 */
	setLeakCheck(accountId: string, isOn: boolean): Promise<void>;
	/** Ticks off a password that a former Member could see. Only this Device remembers it. */
	notePasswordHandled(
		accountId: string,
		itemId: string,
		isHandled: boolean,
	): Promise<void>;
	trashItem(
		input: TrashItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	restoreItem(
		input: RestoreItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	moveItem(
		input: MoveItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	/**
	 * Resolves when the copy is checked and the original is in the Trash. Core goes on without the page,
	 * and a Lock of one of the Accounts can leave the Item in both.
	 */
	moveItemToAccount(
		input: MoveItemToAccountInput,
		options?: RuntimeCallOptions,
	): Promise<{ accountId: string; itemId: string }>;
	permanentlyDeleteItem(
		input: PermanentlyDeleteItemInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAccepted>;
	/**
	 * Durably accepts one ordered Import batch. Resolving means the batch survives a restart, not
	 * that the Server applied it.
	 */
	importItems(
		input: ImportItemsInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeImportBatchAccepted>;
	/** The refused change goes and the new Items come in one step. */
	saveUnsavedChange(
		input: SaveUnsavedChangeInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	/**
	 * Answers which version of an Item counts that two people changed. The other password is in the
	 * Password history afterwards. `false` means that somebody has changed the Item again since then:
	 * nothing happened, and the question is about the new version.
	 */
	chooseVersion(
		input: Omit<Extract<RuntimeRequest, { type: "chooseVersion" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<boolean>;
	/**
	 * Gives the Server back everything that it has lost, in one step: every change that was refused with
	 * `server_is_older`. `vaultId` is for Items whose own Vault is gone. `left` of them stay as they are.
	 */
	saveNewerItems(
		input: Omit<Extract<RuntimeRequest, { type: "saveNewerItems" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<{ saved: number; left: number }>;
	/** The person lets a refused change go. Its content is gone afterwards. */
	dismissUnsavedChange(
		input: DismissUnsavedChangeInput,
		options?: RuntimeCallOptions,
	): Promise<void>;
	listItemShareLinks(
		input: ListItemShareLinksInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeItemShareLinks>;
	listOwnShareLinks(
		input: { accountId: string },
		options?: RuntimeCallOptions,
	): Promise<RuntimeOwnShareLinks>;
	listShareAccessLogs(
		input: ListShareAccessLogsInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeShareAccessLogs>;
	revokeShareLink(
		input: RevokeShareLinkInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeShareLinkRevoked>;
	renameAttachment(
		input: RenameAttachmentInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAttachmentRenamed>;
	deleteAttachment(
		input: DeleteAttachmentInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAttachmentDeleted>;
	/** The one-time code of this moment. */
	itemTotp(
		input: { accountId: string; itemId: string },
		options?: RuntimeCallOptions,
	): Promise<string>;
	/** What makes the codes, for the form that shows or replaces it. Nothing else needs it. */
	itemTotpKey(
		input: { accountId: string; itemId: string },
		options?: RuntimeCallOptions,
	): Promise<string>;
	downloadAttachment(
		input: DownloadAttachmentInput,
		options?: RuntimeCallOptions,
	): Promise<Blob>;
	uploadAttachment(
		input: UploadAttachmentInput,
		file: Blob,
		options?: RuntimeCallOptions,
	): Promise<RuntimeAttachmentUploaded>;
	/** Online-only and never queued; offline rejects with `CONNECTION_REQUIRED`. */
	createShare(
		input: CreateShareInput,
		options?: RuntimeCallOptions,
	): Promise<RuntimeCreatedShare>;
	/**
	 * The opened content of these Vaults, for a backup that the host writes. Core checks the master
	 * password on this Device first: `CREDENTIALS_REJECTED` for a wrong one, and `RATE_LIMITED` after five.
	 */
	exportVaults(
		input: Omit<Extract<RuntimeRequest, { type: "exportVaults" }>, "type">,
		options?: RuntimeCallOptions,
	): Promise<VaultExport>;
	/** The Items observation for one Account. The same Account returns the same store. */
	items(accountId: string): RuntimeStore<ItemsProjection>;
	operations(accountId: string): RuntimeStore<OperationsProjection>;
	/** Whether Travel mode is on, as this Device heard it last. */
	travelMode(accountId: string): RuntimeStore<TravelModeProjection>;
	/** Authority-only writable Vault metadata across all unlocked Accounts on this Device. */
	writableVaults(): RuntimeStore<WritableVaultCatalogProjection>;
	/** One Account's status, or the Device aggregate when no Account is named. */
	status(accountId?: string | null): RuntimeStore<RuntimeStatusProjection>;
	/**
	 * The Device session: one Device-wide status observation reconciled against the host's
	 * active-Account pointer. Open it once at the composition root and never tear it down —
	 * `status(accountId)` answers `ACCOUNT_MISSING` for an uninstalled Account, while the
	 * Device-wide form survives sign-in, sign-out, lock, and Account switch.
	 */
	session(): Subscribable<RuntimeSessionSnapshot>;
	/** Moves the host's active-Account pointer. A UI selection, never Runtime scope. */
	selectAccount(accountId: string | null): void;
	/** The Account an action applies to; an explicit offer outranks the stored pointer. */
	resolveAccount(preferred?: string | null): string | null;
	close(): Promise<void>;
}

export interface RuntimeClientOptions {
	transport: RuntimeTransport;
	schedule?: Schedule;
	releaseGraceMs?: number;
	/** Where the active-Account pointer lives. In memory when the host supplies none. */
	activeAccount?: ActiveAccountStorage;
}

async function base64(file: Blob): Promise<string> {
	let binary = "";
	for (const byte of new Uint8Array(await file.arrayBuffer()))
		binary += String.fromCharCode(byte);
	return btoa(binary);
}

let clients = 0;

/** A page may hand over the Vaults of a list as they are, with their names. */
function withoutNames(vaults: readonly VaultAccess[]): VaultAccess[] {
	return vaults.map(({ vaultId, role }) => ({ vaultId, role }));
}

export function createRuntimeClient(
	options: RuntimeClientOptions,
): RuntimeClient {
	const transport = options.transport;
	const registry = new ObservationRegistry(
		options satisfies ObservationRegistryOptions,
	);
	clients += 1;
	const prefix = `client-${clients}`;
	let requests = 0;
	const session = new RuntimeSession(
		registry.store<RuntimeStatusProjection>({
			type: "runtimeStatus",
			accountId: null,
		} satisfies ObservationRequest),
		options.activeAccount ?? createMemoryActiveAccountStorage(),
	);

	async function exchange<Variant extends RuntimeResponse["type"]>(
		request: RuntimeRequest,
		expected: Variant | readonly Variant[],
		callOptions: (RuntimeCallOptions & { file?: Blob }) | undefined,
	): Promise<{
		response: Extract<RuntimeResponse, { type: Variant }>;
		file?: Blob;
	}> {
		requests += 1;
		const { json, file } = await transport.request(
			`${prefix}-request-${requests}`,
			JSON.stringify(request),
			callOptions,
		);
		const response = decodeOutcome(json);
		if (
			typeof expected === "string"
				? response.type !== expected
				: !expected.includes(response.type as Variant)
		) {
			throw new RuntimeRequestError(
				"INVARIANT_VIOLATION",
				`The Runtime answered ${request.type} with ${response.type}`,
			);
		}
		return {
			response: response as Extract<RuntimeResponse, { type: Variant }>,
			file,
		};
	}

	const call = async <Variant extends RuntimeResponse["type"]>(
		request: RuntimeRequest,
		expected: Variant | readonly Variant[],
		callOptions: RuntimeCallOptions | undefined,
	) => (await exchange(request, expected, callOptions)).response;

	return {
		giveAccess: async ({ vaults, ...input }, options) => {
			const { results } = await call(
				{ type: "giveAccess", ...input, vaults: withoutNames(vaults) },
				"accessGiven",
				options,
			);
			return results;
		},
		dismissWaitingVault: async (input, options) => {
			await call(
				{ type: "dismissWaitingVault", ...input },
				"waitingVaultDismissed",
				options,
			);
		},
		hideFormerMember: async (input, options) => {
			await call(
				{ type: "hideFormerMember", ...input },
				"formerMemberHidden",
				options,
			);
		},
		readKeyWords: async (input, options) => {
			const { words } = await call(
				{ type: "readKeyWords", ...input },
				"keyWordsRead",
				options,
			);
			return words;
		},
		leaveTeam: async (input, options) => {
			await call({ type: "leaveTeam", ...input }, "teamLeft", options);
		},
		unlockAccount: async (input, options) => {
			await call(
				{ type: "unlockAccount", ...input },
				"accountUnlocked",
				options,
			);
		},
		removeTeamMember: (input, options) =>
			call({ type: "removeTeamMember", ...input }, "memberRemoved", options),
		removeVaultMember: (input, options) =>
			call({ type: "removeVaultMember", ...input }, "memberRemoved", options),
		replaceVaultKey: (input, options) =>
			call(
				{ type: "replaceVaultKey", ...input },
				["vaultKeyReplaced", "vaultKeyLeavesUnreadable"] as const,
				options,
			),
		confirmVaultKey: async (input, options) => {
			await call(
				{ type: "confirmVaultKey", ...input },
				"vaultKeyConfirmed",
				options,
			);
		},
		listMyTeamInvitations: async (input, options) =>
			(
				await call(
					{ type: "listMyTeamInvitations", ...input },
					"myTeamInvitations",
					options,
				)
			).invitations,
		acceptMyTeamInvitation: (input, options) =>
			call(
				{ type: "acceptMyTeamInvitation", ...input },
				[
					"myTeamInvitationAccepted",
					"myTeamInvitationAcceptRefreshRequired",
					"myTeamInvitationUncertain",
				] as const,
				options,
			),
		declineMyTeamInvitation: (input, options) =>
			call(
				{ type: "declineMyTeamInvitation", ...input },
				["myTeamInvitationDeclined", "myTeamInvitationUncertain"] as const,
				options,
			),
		createTeamInvitation: ({ vaults, ...input }, options) =>
			call(
				{
					type: "createTeamInvitation",
					...input,
					vaults: withoutNames(vaults),
				},
				["teamInvitationCreated", "teamInvitationUncertain"] as const,
				options,
			),
		setTeamInvitationVaults: async ({ vaults, ...input }, options) => {
			await call(
				{
					type: "setTeamInvitationVaults",
					...input,
					vaults: withoutNames(vaults),
				},
				"teamInvitationVaultsSet",
				options,
			);
		},
		cancelTeamInvitation: (input, options) =>
			call(
				{ type: "cancelTeamInvitation", ...input },
				["teamInvitationCancelled", "teamInvitationAdminUncertain"] as const,
				options,
			),
		resendTeamInvitation: (input, options) =>
			call(
				{ type: "resendTeamInvitation", ...input },
				["teamInvitationResent", "teamInvitationAdminUncertain"] as const,
				options,
			),
		readTeamPage: async (input, options) =>
			(await call({ type: "readTeamPage", ...input }, "teamPage", options))
				.page,
		readCurrentUser: async (input, options) =>
			(
				await call(
					{ type: "readCurrentUser", ...input },
					"currentUser",
					options,
				)
			).user,
		readDeviceSessions: async (input, options) =>
			(
				await call(
					{ type: "readDeviceSessions", ...input },
					"deviceSessions",
					options,
				)
			).sessions,
		renameDeviceSession: (input, options) =>
			call(
				{ type: "renameDeviceSession", ...input },
				"deviceSessionRenamed",
				options,
			),
		revokeDeviceSession: (input, options) =>
			call(
				{ type: "revokeDeviceSession", ...input },
				["deviceSessionRevoked", "currentDeviceSessionRevokeRefused"] as const,
				options,
			),
		readTeamAdmin: async (input, options) =>
			(await call({ type: "readTeamAdmin", ...input }, "teamAdmin", options))
				.admin,
		readTeamMemberAccess: async (input, options) =>
			(
				await call(
					{ type: "readTeamMemberAccess", ...input },
					"teamMemberAccess",
					options,
				)
			).access,
		readAuditLog: async (input, options) =>
			(await call({ type: "readAuditLog", ...input }, "auditLog", options)).log,
		async updateTeam(input, callOptions) {
			const { teamId } = await call(
				{ type: "updateTeam", ...input },
				"teamUpdated",
				callOptions,
			);
			return { teamId };
		},
		findServer: async (input, options) =>
			(await call({ type: "findServer", ...input }, "serverSearched", options))
				.answer,
		async readServerAddress(accountId, options) {
			const { address, shareLinksOpen } = await call(
				{ type: "readServerAddress", accountId },
				"serverAddress",
				options,
			);
			return { address, shareLinksOpen };
		},
		async setShareLinksOpen(input, options) {
			await call(
				{ type: "setShareLinksOpen", ...input },
				"shareLinksOpenSet",
				options,
			);
		},
		sendTestMail: async (accountId, options) =>
			(await call({ type: "sendTestMail", accountId }, "testMail", options))
				.outcome,
		async setTeamImage({ file, ...target }, callOptions) {
			await call(
				file
					? { type: "setTeamImage", ...target, image: await base64(file) }
					: { type: "removeTeamImage", ...target },
				"teamUpdated",
				callOptions,
			);
		},
		async setVaultImage({ file, ...target }, callOptions) {
			await call(
				file
					? { type: "setVaultImage", ...target, image: await base64(file) }
					: { type: "removeVaultImage", ...target },
				"vaultChanged",
				callOptions,
			);
		},
		async convertVaultType(input, callOptions) {
			await call(
				{ type: "convertVaultType", ...input },
				"vaultChanged",
				callOptions,
			);
		},
		async updateVaultMemberRole(input, callOptions) {
			const { vaultId, userId, role } = await call(
				{ type: "updateVaultMemberRole", ...input },
				"vaultMemberRoleUpdated",
				callOptions,
			);
			return { vaultId, userId, role };
		},
		updateTeamMemberRole: async (input, options) => {
			await call(
				{ type: "updateTeamMemberRole", ...input },
				"teamMemberRoleUpdated",
				options,
			);
		},
		exportVaults: async (input, callOptions) =>
			(
				await call(
					{ type: "exportVaults", ...input },
					"vaultsExported",
					callOptions,
				)
			).export,
		async signIn(input, callOptions) {
			const { accountId, userId } = await call(
				{ type: "signIn", ...input },
				"signedIn",
				callOptions,
			);
			// The Account a ceremony just installed is the one the host is looking at.
			session.select(accountId);
			return { accountId, userId };
		},
		async prepareSignup(callOptions) {
			const { secretKey, recoveryKey } = await call(
				{ type: "prepareSignup" },
				"signupPrepared",
				callOptions,
			);
			return { secretKey, recoveryKey };
		},
		async completeSignup(input, callOptions) {
			const { accountId } = await call(
				{ type: "completeSignup", ...input },
				"signupCompleted",
				callOptions,
			);
			if (accountId !== null) session.select(accountId);
			return { accountId };
		},
		async sendRecoveryCode(input, callOptions) {
			await call(
				{ type: "sendRecoveryCode", ...input },
				"recoveryCodeSent",
				callOptions,
			);
		},
		async verifyRecovery(input, callOptions) {
			const { accepted } = await call(
				{ type: "verifyRecovery", ...input },
				"recoveryCodeChecked",
				callOptions,
			);
			return accepted;
		},
		async prepareRecovery(recoveryKey, callOptions) {
			const answer = await call(
				{ type: "prepareRecovery", recoveryKey },
				["recoveryPrepared", "recoveryKeyRejected"] as const,
				callOptions,
			);
			if (answer.type === "recoveryKeyRejected") return null;
			return { secretKey: answer.secretKey, recoveryKey: answer.recoveryKey };
		},
		async recoverAccount(input, callOptions) {
			const { accountId } = await call(
				{ type: "recoverAccount", ...input },
				"accountRecovered",
				callOptions,
			);
			if (accountId !== null) session.select(accountId);
			return { accountId };
		},
		async prepareAccountKey(input, callOptions) {
			const { key } = await call(
				{ type: "prepareAccountKey", ...input },
				"accountKeyPrepared",
				callOptions,
			);
			return key;
		},
		async prepareEmergencyKit(input, callOptions) {
			const { kit } = await call(
				{ type: "prepareAccountKey", ...input },
				"accountKeyPrepared",
				callOptions,
			);
			return kit;
		},
		async changeName(input, callOptions) {
			await call({ type: "changeName", ...input }, "nameChanged", callOptions);
		},
		async checkEmergencyKit(input, callOptions) {
			const { isRight } = await call(
				{ type: "checkEmergencyKit", ...input },
				"emergencyKitChecked",
				callOptions,
			);
			return isRight;
		},
		async makePassword(recipe) {
			const { made } = await call(
				{ type: "makePassword", recipe },
				"passwordMade",
				undefined,
			);
			return made;
		},
		async writeEmergencyKit(kit) {
			const { text } = await call(
				{ type: "writeEmergencyKit", kit },
				"emergencyKitWritten",
				undefined,
			);
			return text;
		},
		async readEmergencyKit(text) {
			const { kit } = await call(
				{ type: "readEmergencyKit", text },
				"emergencyKitRead",
				undefined,
			);
			return kit ?? null;
		},
		async prepareEmailChange(input, callOptions) {
			const { codeRequired } = await call(
				{ type: "prepareEmailChange", ...input },
				"emailChangePrepared",
				callOptions,
			);
			return codeRequired;
		},
		async enableTravelMode(input, callOptions) {
			const { result } = await call(
				{ type: "enableTravelMode", ...input },
				"travelMode",
				callOptions,
			);
			return result;
		},
		async disableTravelMode(input, callOptions) {
			const { result } = await call(
				{ type: "disableTravelMode", ...input },
				"travelMode",
				callOptions,
			);
			return result;
		},
		changeCredentials(input, callOptions) {
			return call(
				{ type: "changeCredentials", ...input },
				"credentialsChanged",
				callOptions,
			);
		},
		async discardAccountSetup(callOptions) {
			await call(
				{ type: "discardAccountSetup" },
				"accountSetupDiscarded",
				callOptions,
			);
		},
		async quickUnlock(input, callOptions) {
			const { accountId, userId } = await call(
				{ type: "quickUnlock", ...input },
				"signedIn",
				callOptions,
			);
			session.select(accountId);
			return { accountId, userId };
		},
		async quickUnlockAccounts(input, callOptions) {
			const { accounts } = await call(
				{ type: "quickUnlockAccounts", ...input },
				"accountsUnlocked",
				callOptions,
			);
			return accounts;
		},
		async biometricAvailability(accountIds, callOptions) {
			const { hardware, accounts } = await call(
				{ type: "biometricAvailability", accountIds },
				"biometricAvailability",
				callOptions,
			);
			return { hardware, accounts };
		},
		async biometricUnlock(input, callOptions) {
			const { accounts } = await call(
				{ type: "biometricUnlockAccounts", ...input },
				"biometricUnlock",
				callOptions,
			);
			return accounts;
		},
		async followDesktopApp(asker, accounts, callOptions) {
			const { requests } = await call(
				{ type: "followDesktopApp", asker, accounts },
				"unlockKeysRequested",
				callOptions,
			);
			return requests;
		},
		async requestUnlockKey(asker, accountId, callOptions) {
			const { requests } = await call(
				{ type: "requestUnlockKey", asker, accountId },
				"unlockKeysRequested",
				callOptions,
			);
			return requests;
		},
		async requestAccounts(input) {
			const { request } = await call(
				{ type: "requestAccounts", ...input },
				"accountsRequested",
				undefined,
			);
			return request;
		},
		async takeAccounts(answer) {
			const { accountIds } = await call(
				{ type: "takeAccounts", answer },
				"accountsTaken",
				undefined,
			);
			return accountIds;
		},
		async unlockWithKey(answer, callOptions) {
			await call(
				{ type: "unlockWithKey", answer },
				"accessChanged",
				callOptions,
			);
		},
		async setBiometricEnabled(accountId, enabled, callOptions) {
			const answer = await call(
				{ type: "setBiometricEnabled", accountId, enabled },
				"biometricEnabled",
				callOptions,
			);
			return answer.enabled;
		},
		async masterPasswordReentryPeriod(accountId, callOptions) {
			const { masterPasswordReentryPeriodMs } = await call(
				{ type: "localSecuritySettings", accountId },
				"localSecuritySettings",
				callOptions,
			);
			return Number(masterPasswordReentryPeriodMs);
		},
		async setMasterPasswordReentryPeriod(periodMs, callOptions) {
			const answer = await call(
				{ type: "setMasterPasswordReentryPeriod", periodMs: String(periodMs) },
				"masterPasswordReentryPeriod",
				callOptions,
			);
			return Number(answer.periodMs);
		},
		async lock(accountId, callOptions) {
			const answer = await call(
				{ type: "lock", accountId },
				"accessChanged",
				callOptions,
			);
			return { accountId: answer.accountId, access: answer.access };
		},
		async signOut(accountId, callOptions) {
			const answer = await call(
				{ type: "signOut", accountId },
				"accessChanged",
				callOptions,
			);
			return { accountId: answer.accountId, access: answer.access };
		},
		async removeAccount(accountId, callOptions) {
			return teardownOutcome(
				await call(
					{ type: "removeAccount", accountId },
					"teardown",
					callOptions,
				),
			);
		},
		async deleteAccount(input, callOptions) {
			const { outcome } = await call(
				{ type: "deleteAccount", ...input },
				"accountDeletion",
				callOptions,
			);
			return outcome;
		},
		async recordActivity(accountId, callOptions) {
			await call(
				{ type: "recordActivity", accountId, kind: "interaction" },
				"activityRecorded",
				callOptions,
			);
		},
		async inactivityTimeout(accountId, callOptions) {
			const { inactivityTimeoutMs } = await call(
				{ type: "localSecuritySettings", accountId },
				"localSecuritySettings",
				callOptions,
			);
			return Number(inactivityTimeoutMs);
		},
		async setInactivityTimeout(accountId, timeoutMs, callOptions) {
			const { inactivityTimeoutMs } = await call(
				{
					type: "setInactivityTimeout",
					accountId,
					timeoutMs: String(timeoutMs),
				},
				"localSecuritySettings",
				callOptions,
			);
			return Number(inactivityTimeoutMs);
		},
		async recheckDevice(callOptions) {
			const { restartRequired } = await call(
				{ type: "recheckDevice" },
				"deviceRechecked",
				callOptions,
			);
			return { restartRequired };
		},
		async networkReturned(callOptions) {
			await call(
				{ type: "networkReturned" },
				"networkReturnNoted",
				callOptions,
			);
		},
		async setLanguage(language, callOptions) {
			await call({ type: "setLanguage", language }, "languageSet", callOptions);
		},
		async wipe(callOptions) {
			return teardownOutcome(
				await call({ type: "wipe" }, "teardown", callOptions),
			);
		},
		async inspectLocalData(callOptions) {
			const { accounts } = await call(
				{ type: "inspectLocalData" },
				"localData",
				callOptions,
			);
			return accounts;
		},
		async resetLocalData(callOptions) {
			await call({ type: "resetLocalData" }, "localDataReset", callOptions);
		},
		async acknowledgeLostChanges(accountId, callOptions) {
			await call(
				{ type: "acknowledgeLostChanges", accountId },
				"lostChangesAcknowledged",
				callOptions,
			);
		},
		async createVault(input, callOptions) {
			const { operationId, vaultId, replicaRevision } = await call(
				{ type: "createVault", ...input },
				"vaultCreationAccepted",
				callOptions,
			);
			return { operationId, vaultId, replicaRevision };
		},
		async updateVault(input, callOptions) {
			await call(
				{ type: "updateVault", ...input },
				"vaultUpdateAccepted",
				callOptions,
			);
		},
		async deleteVault(input, callOptions) {
			await call(
				{ type: "deleteVault", ...input },
				"vaultDeletionAccepted",
				callOptions,
			);
		},
		async createItem(input, callOptions) {
			const { operationId, itemId, replicaRevision } = fitting(
				await call(
					{ type: "createItem", ...input },
					["accepted", "itemDraftRefused"],
					callOptions,
				),
			);
			return { operationId, itemId, replicaRevision };
		},
		async updateItem(input, callOptions) {
			return fitting(
				await call(
					{ type: "updateItem", ...input },
					["accepted", "itemEditNotSaved", "itemDraftRefused"],
					callOptions,
				),
			);
		},
		async checkItemDraft(input, callOptions) {
			fitting(
				await call(
					{ type: "checkItemDraft", ...input },
					["itemDraftFits", "itemDraftRefused"],
					callOptions,
				),
			);
		},
		async suggestItemValues(input) {
			const { suggestions } = await call(
				{ type: "suggestItemValues", ...input },
				"itemValuesSuggested",
				undefined,
			);
			return suggestions;
		},
		async keepDraft(input) {
			await call({ type: "keepDraft", ...input }, "noted", undefined);
		},
		async readDraft(accountId) {
			const { draft } = await call(
				{ type: "readDraft", accountId },
				"draftRead",
				undefined,
			);
			return draft ?? null;
		},
		async dropDraft(accountId) {
			await call({ type: "dropDraft", accountId }, "noted", undefined);
		},
		async countVaultItems(input) {
			const { items, trashed } = await call(
				{ type: "countVaultItems", ...input },
				"vaultItemsCounted",
				undefined,
			);
			return { items, trashed };
		},
		async countTwins(input) {
			const { count } = await call(
				{ type: "countTwins", ...input },
				"twinsCounted",
				undefined,
			);
			return count;
		},
		async countPasswordsSeen(input) {
			const { count } = await call(
				{ type: "countPasswordsSeen", ...input },
				"passwordsSeenCounted",
				undefined,
			);
			return count;
		},
		async readTotpLink(link) {
			const { setup } = await call(
				{ type: "readTotpLink", link },
				"totpLinkRead",
				undefined,
			);
			return setup;
		},
		async suggestVaultIcon(name) {
			const { icon } = await call(
				{ type: "suggestVaultIcon", name },
				"vaultIconSuggested",
				undefined,
			);
			return icon;
		},
		async duplicateItem(input, callOptions) {
			return accepted(
				await call(
					{ type: "duplicateItem", ...input },
					"accepted",
					callOptions,
				),
			);
		},
		async setItemFavorite(input, callOptions) {
			return accepted(
				await call(
					{ type: "setItemFavorite", ...input },
					"accepted",
					callOptions,
				),
			);
		},
		async noteItemUsed(accountId, itemId) {
			await call(
				{ type: "noteItemUsed", accountId, itemId },
				"noted",
				undefined,
			);
		},
		async findLogins(address, callOptions) {
			const { logins } = await call(
				{ type: "findLogins", address },
				"loginsFound",
				callOptions,
			);
			return logins;
		},
		async fillIn(input, callOptions) {
			const { values, hasMore } = await call(
				{ type: "fillIn", ...input },
				"filledIn",
				callOptions,
			);
			return { values, hasMore };
		},
		async fillInNext(input, callOptions) {
			const { values, hasMore } = await call(
				{ type: "fillInNext", ...input },
				"filledIn",
				callOptions,
			);
			return { values, hasMore };
		},
		async findWhatToSave(input, callOptions) {
			const { answer } = await call(
				{ type: "findWhatToSave", ...input },
				"whatToSave",
				callOptions,
			);
			return answer;
		},
		async findServerLogins(input, callOptions) {
			const { answer } = await call(
				{ type: "findServerLogins", ...input },
				"serverLogins",
				callOptions,
			);
			return answer;
		},
		useServerLogin: (input, callOptions) =>
			call({ type: "useServerLogin", ...input }, "filledIn", callOptions),
		async setServerSignIn(input) {
			await call({ type: "setServerSignIn", ...input }, "noted", undefined);
		},
		async serverSignIns(accountId, callOptions) {
			const { own } = await call(
				{ type: "readServerSignIns", accountId },
				"serverSignIns",
				callOptions,
			);
			return own;
		},
		setLoginCode: (input, callOptions) =>
			call({ type: "setLoginCode", ...input }, "accepted", callOptions),
		setLoginPassword: (input, callOptions) =>
			call({ type: "setLoginPassword", ...input }, "accepted", callOptions),
		setLoginAddress: (input, callOptions) =>
			call({ type: "setLoginAddress", ...input }, "accepted", callOptions),
		async findPasskeys(input, callOptions) {
			const { choices } = await call(
				{ type: "findPasskeys", ...input },
				"passkeyChoices",
				callOptions,
			);
			return choices;
		},
		async findPasskeyPlaces(input, callOptions) {
			const { choices } = await call(
				{ type: "findPasskeyPlaces", ...input },
				"passkeyChoices",
				callOptions,
			);
			return choices;
		},
		async usePasskey(accountId, passkey, callOptions) {
			const { assertion } = await call(
				{ type: "usePasskey", accountId, passkey },
				"passkeyUsed",
				callOptions,
			);
			return assertion;
		},
		async createPasskey(accountId, passkey, callOptions) {
			const answer = await call(
				{ type: "createPasskey", accountId, passkey },
				["passkeyCreated", "passkeyExists"] as const,
				callOptions,
			);
			return answer.type === "passkeyCreated" ? answer.created : null;
		},
		async noteVaultOpened(accountId, vaultId) {
			await call(
				{ type: "noteVaultOpened", accountId, vaultId },
				"noted",
				undefined,
			);
		},
		async noteMadePassword(input) {
			await call({ type: "noteMadePassword", ...input }, "noted", undefined);
		},
		async madePasswords(accountId, callOptions) {
			const { passwords } = await call(
				{ type: "readMadePasswords", accountId },
				"madePasswords",
				callOptions,
			);
			return passwords;
		},
		async noteShownForm(input) {
			await call({ type: "noteShownForm", ...input }, "noted", undefined);
		},
		async shownForms(address, callOptions) {
			const { forms } = await call(
				{ type: "findShownForms", address },
				"shownForms",
				callOptions,
			);
			return forms;
		},
		async setQuietWebsite(input) {
			await call({ type: "setQuietWebsite", ...input }, "noted", undefined);
		},
		async quietWebsites(accountId, callOptions) {
			const { websites } = await call(
				{ type: "readQuietWebsites", accountId },
				"quietWebsites",
				callOptions,
			);
			return websites;
		},
		async setLeakCheck(accountId, isOn) {
			await call({ type: "setLeakCheck", accountId, isOn }, "noted", undefined);
		},
		async notePasswordHandled(accountId, itemId, isHandled) {
			await call(
				{ type: "notePasswordHandled", accountId, itemId, isHandled },
				"noted",
				undefined,
			);
		},
		async trashItem(input, callOptions) {
			return accepted(
				await call({ type: "trashItem", ...input }, "accepted", callOptions),
			);
		},
		async restoreItem(input, callOptions) {
			return accepted(
				await call({ type: "restoreItem", ...input }, "accepted", callOptions),
			);
		},
		async moveItem(input, callOptions) {
			return accepted(
				await call({ type: "moveItem", ...input }, "accepted", callOptions),
			);
		},
		async moveItemToAccount(input, callOptions) {
			const { accountId, itemId } = await call(
				{ type: "moveItemToAccount", ...input },
				"itemMovedToAccount",
				callOptions,
			);
			return { accountId, itemId };
		},
		async permanentlyDeleteItem(input, callOptions) {
			return accepted(
				await call(
					{ type: "permanentlyDeleteItem", ...input },
					"accepted",
					callOptions,
				),
			);
		},
		async importItems(input, callOptions) {
			const { operationId, vaultId, itemIds, replicaRevision } = await call(
				{ type: "importItems", ...input },
				"importBatchAccepted",
				callOptions,
			);
			return { operationId, vaultId, itemIds, replicaRevision };
		},
		async saveUnsavedChange(input, callOptions) {
			await call(
				{ type: "saveUnsavedChange", ...input },
				"importBatchAccepted",
				callOptions,
			);
		},
		async chooseVersion(input, callOptions) {
			const answer = await call(
				{ type: "chooseVersion", ...input },
				["versionChosen", "itemEditNotSaved"],
				callOptions,
			);
			return answer.type === "versionChosen";
		},
		async saveNewerItems(input, callOptions) {
			const { saved, left } = await call(
				{ type: "saveNewerItems", ...input },
				"newerItemsSaved",
				callOptions,
			);
			return { saved, left };
		},
		async dismissUnsavedChange(input, callOptions) {
			await call(
				{ type: "dismissUnsavedChange", ...input },
				"unsavedChangeDismissed",
				callOptions,
			);
		},
		async listItemShareLinks(input, callOptions) {
			const { type: _, ...result } = await call(
				{ type: "listItemShareLinks", ...input },
				"itemShareLinks",
				callOptions,
			);
			return result;
		},
		async listOwnShareLinks(input, callOptions) {
			const { links } = await call(
				{ type: "listOwnShareLinks", ...input },
				"ownShareLinks",
				callOptions,
			);
			return links;
		},
		async listShareAccessLogs(input, callOptions) {
			const { type: _, ...result } = await call(
				{ type: "listShareAccessLogs", ...input },
				"shareAccessLogs",
				callOptions,
			);
			return result;
		},
		async revokeShareLink(input, callOptions) {
			const { type: _, ...result } = await call(
				{ type: "revokeShareLink", ...input },
				"shareLinkRevoked",
				callOptions,
			);
			return result;
		},
		async renameAttachment(input, callOptions) {
			const { accountId, attachmentId } = await call(
				{ type: "renameAttachment", ...input },
				"attachmentRenamed",
				callOptions,
			);
			return { accountId, attachmentId };
		},
		async deleteAttachment(input, callOptions) {
			const { accountId, attachmentId } = await call(
				{ type: "deleteAttachment", ...input },
				"attachmentDeleted",
				callOptions,
			);
			return { accountId, attachmentId };
		},
		async itemTotp(input, callOptions) {
			const { code } = await call(
				{ type: "itemTotp", ...input },
				"itemTotp",
				callOptions,
			);
			return code;
		},
		async itemTotpKey(input, callOptions) {
			const { key } = await call(
				{ type: "itemTotpKey", ...input },
				"itemTotpKey",
				callOptions,
			);
			return key;
		},
		async downloadAttachment(input, callOptions) {
			const { file } = await exchange(
				{ type: "downloadAttachment", ...input },
				"attachmentDownloaded",
				callOptions,
			);
			if (file === undefined)
				throw new RuntimeRequestError(
					"INVARIANT_VIOLATION",
					"The Runtime finished a download without its file",
				);
			return file;
		},
		async uploadAttachment(input, file, callOptions) {
			const { response } = await exchange(
				{ type: "uploadAttachment", ...input, fileSize: String(file.size) },
				"attachmentUploaded",
				{ ...callOptions, file },
			);
			const { attachmentId, replicaRevision } = response;
			return { attachmentId, replicaRevision };
		},
		createShare: (input, callOptions) =>
			call(
				{ type: "createShare", ...input },
				["shareLinkCreated", "shareLinkRefused"] as const,
				callOptions,
			),
		items(accountId) {
			return registry.store<ItemsProjection>({
				type: "items",
				accountId,
			} satisfies ObservationRequest);
		},
		operations(accountId) {
			return registry.store<OperationsProjection>({
				type: "operations",
				accountId,
			});
		},
		travelMode(accountId) {
			return registry.store<TravelModeProjection>({
				type: "travelMode",
				accountId,
			});
		},
		writableVaults() {
			return registry.store<WritableVaultCatalogProjection>({
				type: "writableVaultCatalog",
			} satisfies ObservationRequest);
		},
		status(accountId) {
			return registry.store<RuntimeStatusProjection>({
				type: "runtimeStatus",
				accountId: accountId ?? null,
			} satisfies ObservationRequest);
		},
		session() {
			return session.store;
		},
		selectAccount(accountId) {
			session.select(accountId);
		},
		resolveAccount(preferred) {
			return session.resolve(preferred);
		},
		close() {
			return transport.close();
		},
	};
}

function teardownOutcome(answer: RuntimeTeardownResponse): RuntimeTeardown {
	const { scope, status, failures } = answer;
	return { scope, status, failures: failures ?? [] };
}

function accepted(
	answer: Extract<RuntimeResponse, { type: "accepted" }>,
): RuntimeAccepted {
	const { operationId, itemId, replicaRevision } = answer;
	return { operationId, itemId, replicaRevision };
}

/** What Core answered to a form, unless a line of it is wrong. */
function fitting<Answer extends { type: string }>(
	answer: Answer,
): Exclude<Answer, { type: "itemDraftRefused" }> {
	const refused = answer as { type: string; field?: ItemDraftField };
	if (refused.type === "itemDraftRefused" && refused.field)
		throw new ItemDraftRefused(refused.field);
	return answer as Exclude<Answer, { type: "itemDraftRefused" }>;
}

/**
 * Unwraps the declared outcome envelope. A failure becomes a typed error carrying its code;
 * the Rust `message` never becomes the thrown `message`, so it cannot reach a person.
 */
export function decodeOutcome(responseJson: string): RuntimeResponse {
	let outcome: RuntimeOutcome;
	try {
		outcome = JSON.parse(responseJson) as RuntimeOutcome;
	} catch {
		throw new RuntimeRequestError(
			"INVARIANT_VIOLATION",
			"The Runtime answered with text that is not the outcome envelope",
		);
	}
	if (outcome.type === "failed") {
		throw new RuntimeRequestError(
			outcome.value.code,
			outcome.value.message,
			outcome.value.teamPageProblem ?? undefined,
		);
	}
	return outcome.value;
}
