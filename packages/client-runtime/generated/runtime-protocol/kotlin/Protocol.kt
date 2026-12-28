// This file is generated. Do not edit.
package com.bittery.mobile.core.protocol

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonClassDiscriminator

@Serializable
enum class AccountAccessState {
	@SerialName("signedOut")
	SignedOut,
	@SerialName("locked")
	Locked,
	@SerialName("unlocked")
	Unlocked,
}

@Serializable
sealed interface AccountDeletionOutcome {
	@Serializable
	@SerialName("deleted")
	data class Deleted(
		val failures: List<TeardownPhase> = emptyList(),
	) : AccountDeletionOutcome {
		override fun toString() = "Deleted"
	}

	@Serializable
	@SerialName("confirmationEmailMismatch")
	data object ConfirmationEmailMismatch : AccountDeletionOutcome

	@Serializable
	@SerialName("blocked")
	data object Blocked : AccountDeletionOutcome
}

@Serializable
data class AccountDisplayIdentity(
	val email: String,
	val name: String,
	val pictureKey: String? = null,
	val secretKeyHint: String,
	val serverUrl: String,
	val teamAvatarUrl: String?,
	val teamName: String?,
	val usesDesktopServer: Boolean? = null,
) {
	override fun toString() = "AccountDisplayIdentity"
}

@Serializable
enum class AccountKeyKind {
	@SerialName("secretKey")
	SecretKey,
	@SerialName("recoveryKey")
	RecoveryKey,
}

@Serializable
data class AccountStatus(
	val access: AccountAccessState,
	val accountId: String,
	val displayIdentity: AccountDisplayIdentity? = null,
	val hidesWebsiteIcons: Boolean = false,
	val lostChanges: Long = 0,
	val offline: OfflineStatus? = null,
	val replicaRevision: String,
	val unsavedChanges: Long = 0,
	val unsentChanges: Long = 0,
	val waitingReason: AccountWaitingReason? = null,
) {
	override fun toString() = "AccountStatus"
}

@Serializable
data class AccountUnlockResult(
	val accountId: String,
	val failure: RuntimeErrorCode?,
) {
	override fun toString() = "AccountUnlockResult"
}

@Serializable
enum class AccountWaitingReason {
	@SerialName("reauthenticationRequired")
	ReauthenticationRequired,
	@SerialName("deviceSignedOut")
	DeviceSignedOut,
	@SerialName("removedFromTeam")
	RemovedFromTeam,
	@SerialName("accountDeleted")
	AccountDeleted,
	@SerialName("serverClosed")
	ServerClosed,
	@SerialName("serverKeyMismatch")
	ServerKeyMismatch,
}

@Serializable
data class Address(
	val city: String,
	val country: String,
	val id: String,
	val state: String,
	val street: String,
	val zip: String,
) {
	override fun toString() = "Address"
}

@Serializable
data class AppOfLogin(
	val name: String,
	val packageName: String,
) {
	override fun toString() = "AppOfLogin"
}

@Serializable
data class AttachmentProjection(
	val accountId: String,
	val attachmentId: String,
	val contentType: String,
	val createdAt: String,
	val fileSize: Int,
	val itemId: String,
	val name: String,
	val uploadedBy: String,
	val vaultId: String,
) {
	override fun toString() = "AttachmentProjection"
}

@Serializable
data class AuthenticatorItemData(
	val customFields: List<CustomField> = emptyList(),
	val linkedItemId: String? = null,
	val notes: String? = null,
	val tags: List<String> = emptyList(),
	val title: String,
	val totpAccountName: String? = null,
	val totpAlgorithm: TotpAlgorithm? = null,
	val totpDigits: Int? = null,
	val totpIssuer: String? = null,
	val totpPeriod: Long? = null,
	val totpSecret: String,
) {
	override fun toString() = "AuthenticatorItemData"
}

@Serializable
data class BiometricAccountAvailability(
	val accountId: String,
	val enabled: Boolean,
	val failure: BiometricFailure?,
) {
	override fun toString() = "BiometricAccountAvailability"
}

@Serializable
data class BiometricAccountUnlock(
	val accountId: String,
	val failure: BiometricFailure?,
) {
	override fun toString() = "BiometricAccountUnlock"
}

@Serializable
enum class BiometricFailure {
	@SerialName("unavailable")
	Unavailable,
	@SerialName("notEnrolled")
	NotEnrolled,
	@SerialName("notEnabled")
	NotEnabled,
	@SerialName("passwordRequired")
	PasswordRequired,
	@SerialName("cancelled")
	Cancelled,
	@SerialName("failed")
	Failed,
	@SerialName("lockedOut")
	LockedOut,
	@SerialName("accountChanged")
	AccountChanged,
	@SerialName("travelUnverified")
	TravelUnverified,
	@SerialName("storageUnavailable")
	StorageUnavailable,
	@SerialName("enrollmentChanged")
	EnrollmentChanged,
}

@Serializable
data class BiometricHardware(
	val hasHardware: Boolean,
	val isEnrolled: Boolean,
	val kind: BiometricKind?,
) {
	override fun toString() = "BiometricHardware"
}

@Serializable
enum class BiometricKind {
	@SerialName("touchId")
	TouchId,
	@SerialName("faceId")
	FaceId,
	@SerialName("windowsHello")
	WindowsHello,
	@SerialName("fingerprint")
	Fingerprint,
	@SerialName("face")
	Face,
	@SerialName("other")
	Other,
}

@Serializable
enum class CardScheme {
	@SerialName("visa")
	Visa,
	@SerialName("mastercard")
	Mastercard,
}

@Serializable
data class CreateShareDraft(
	val accessMode: ShareLinkAccessMode,
	val allowedEmail: String? = null,
	val expiresIn: ShareExpiration,
	val includeOneTimeSecret: Boolean,
	val isOneTimeUse: Boolean,
	val showSenderName: Boolean,
) {
	override fun toString() = "CreateShareDraft"
}

@Serializable
enum class CreateVaultType {
	@SerialName("personal")
	Personal,
	@SerialName("shared")
	Shared,
}

@Serializable
data class CreatedPasskey(
	val attestationObject: String,
	val authenticatorData: String,
	val clientDataJson: String,
	val credentialId: String,
	val publicKey: String,
	val transports: List<String>,
) {
	override fun toString() = "CreatedPasskey"
}

@Serializable
data class CreatedShareLink(
	val expiresAt: String,
	val shareUrl: String,
) {
	override fun toString() = "CreatedShareLink"
}

@Serializable
sealed interface CredentialChange {
	@Serializable
	@SerialName("masterPassword")
	data class MasterPassword(
		val newMasterPassword: String,
	) : CredentialChange {
		override fun toString() = "MasterPassword"
	}

	@Serializable
	@SerialName("email")
	data class Email(
		val code: String?,
		val newEmail: String,
	) : CredentialChange {
		override fun toString() = "Email"
	}

	@Serializable
	@SerialName("secretKey")
	data object SecretKey : CredentialChange

	@Serializable
	@SerialName("recoveryKey")
	data object RecoveryKey : CredentialChange
}

@Serializable
data class CreditCardItemData(
	val billingAddress: String? = null,
	val cardNumber: String? = null,
	val cardholderName: String? = null,
	val customFields: List<CustomField> = emptyList(),
	val cvv: String? = null,
	val expiryDate: String? = null,
	val notes: String? = null,
	val pin: String? = null,
	val tags: List<String> = emptyList(),
	val title: String,
	val totpAccountName: String? = null,
	val totpAlgorithm: TotpAlgorithm? = null,
	val totpDigits: Int? = null,
	val totpIssuer: String? = null,
	val totpPeriod: Long? = null,
	val totpSecret: String? = null,
) {
	override fun toString() = "CreditCardItemData"
}

@Serializable
data class CurrentUserData(
	val hasRecoveryKey: Boolean,
	val kitCheckedAt: String? = null,
	val passwordChangedAt: String,
	val recoveryKeyCreatedAt: String? = null,
	val role: TeamRole,
) {
	override fun toString() = "CurrentUserData"
}

@Serializable
data class CustomField(
	val id: String,
	val label: String,
	val type: CustomFieldKind,
	val value: String,
) {
	override fun toString() = "CustomField"
}

@Serializable
enum class CustomFieldKind {
	@SerialName("text")
	Text,
	@SerialName("password")
	Password,
	@SerialName("email")
	Email,
	@SerialName("url")
	Url,
}

@Serializable
data class DeviceSession(
	val browserName: String?,
	val browserVersion: String?,
	val createdAt: String,
	val deviceName: String?,
	val id: String,
	val ipAddress: String?,
	val isCurrentSession: Boolean,
	val lastActiveAt: String,
	val osName: String?,
	val platform: String,
) {
	override fun toString() = "DeviceSession"
}

@Serializable
sealed interface DraftPlace {
	@Serializable
	@SerialName("new")
	data class New(
		val category: ItemCategory,
	) : DraftPlace {
		override fun toString() = "New"
	}

	@Serializable
	@SerialName("item")
	data class Item(
		val itemId: String,
	) : DraftPlace {
		override fun toString() = "Item"
	}
}

@Serializable
sealed interface DuplicateSourceGuard {
	@Serializable
	@SerialName("authoritative")
	data class Authoritative(
		val itemVersion: Int,
	) : DuplicateSourceGuard {
		override fun toString() = "Authoritative"
	}

	@Serializable
	@SerialName("acceptedOverlay")
	data class AcceptedOverlay(
		val operationId: String,
	) : DuplicateSourceGuard {
		override fun toString() = "AcceptedOverlay"
	}
}

@OptIn(ExperimentalSerializationApi::class)
@JsonClassDiscriminator("category")
@Serializable
sealed interface EditableItemDraft {
	@Serializable
	@SerialName("login")
	data class Login(
		val data: EditableLoginItemData,
	) : EditableItemDraft {
		override fun toString() = "Login"
	}

	@Serializable
	@SerialName("secure-note")
	data class SecureNote(
		val data: SecureNoteItemData,
	) : EditableItemDraft {
		override fun toString() = "SecureNote"
	}

	@Serializable
	@SerialName("credit-card")
	data class CreditCard(
		val data: CreditCardItemData,
	) : EditableItemDraft {
		override fun toString() = "CreditCard"
	}

	@Serializable
	@SerialName("identity")
	data class Identity(
		val data: IdentityItemData,
	) : EditableItemDraft {
		override fun toString() = "Identity"
	}

	@Serializable
	@SerialName("authenticator")
	data class Authenticator(
		val data: AuthenticatorItemData,
	) : EditableItemDraft {
		override fun toString() = "Authenticator"
	}
}

@Serializable
data class EditableLoginItemData(
	val customFields: List<CustomField> = emptyList(),
	val note: String? = null,
	val notes: String? = null,
	val password: String? = null,
	val tags: List<String> = emptyList(),
	val title: String,
	val totpAccountName: String? = null,
	val totpAlgorithm: TotpAlgorithm? = null,
	val totpDigits: Int? = null,
	val totpIssuer: String? = null,
	val totpPeriod: Long? = null,
	val totpSecret: String? = null,
	val url: String? = null,
	val urls: List<String> = emptyList(),
	val username: String? = null,
) {
	override fun toString() = "EditableLoginItemData"
}

@Serializable
data class EmergencyKit(
	val email: String,
	val recoveryKey: String? = null,
	val secretKey: String? = null,
	val serverUrl: String,
) {
	override fun toString() = "EmergencyKit"
}

@Serializable
data class EndedAccess(
	val endedAt: String,
	val vaultId: String,
) {
	override fun toString() = "EndedAccess"
}

@Serializable
enum class ErrorCode {
	@SerialName("INTERNAL_ERROR")
	InternalError,
	@SerialName("BAD_REQUEST")
	BadRequest,
	@SerialName("NOT_FOUND")
	NotFound,
	@SerialName("FORBIDDEN")
	Forbidden,
	@SerialName("UNAUTHORIZED")
	Unauthorized,
	@SerialName("DEVICE_SIGNED_OUT")
	DeviceSignedOut,
	@SerialName("REMOVED_FROM_TEAM")
	RemovedFromTeam,
	@SerialName("ACCOUNT_DELETED")
	AccountDeleted,
	@SerialName("SERVER_CLOSED")
	ServerClosed,
	@SerialName("SERVER_NAME_UNKNOWN")
	ServerNameUnknown,
	@SerialName("SHARE_LINKS_DISABLED")
	ShareLinksDisabled,
	@SerialName("CONFLICT")
	Conflict,
	@SerialName("RATE_LIMITED")
	RateLimited,
	@SerialName("PAYLOAD_TOO_LARGE")
	PayloadTooLarge,
	@SerialName("FILE_LIMIT_REACHED")
	FileLimitReached,
	@SerialName("INVALID_REQUEST")
	InvalidRequest,
	@SerialName("UNSUPPORTED_MEDIA_TYPE")
	UnsupportedMediaType,
	@SerialName("PRECONDITION_REQUIRED")
	PreconditionRequired,
	@SerialName("API_ROUTE_NOT_FOUND")
	ApiRouteNotFound,
	@SerialName("METHOD_NOT_ALLOWED")
	MethodNotAllowed,
	@SerialName("INVALID_QUERY")
	InvalidQuery,
	@SerialName("INVALID_PAGE_LIMIT")
	InvalidPageLimit,
	@SerialName("INVALID_LIMIT")
	InvalidLimit,
	@SerialName("INVALID_CURSOR")
	InvalidCursor,
	@SerialName("INVALID_IF_MATCH")
	InvalidIfMatch,
	@SerialName("INVALID_VERSION")
	InvalidVersion,
	@SerialName("INVALID_EMAIL")
	InvalidEmail,
	@SerialName("ACCOUNT_DELETION_CONFIRMATION_MISMATCH")
	AccountDeletionConfirmationMismatch,
	@SerialName("ACCOUNT_DELETION_BLOCKED")
	AccountDeletionBlocked,
	@SerialName("FIELD_CANNOT_BE_CLEARED")
	FieldCannotBeCleared,
	@SerialName("SEARCH_TOO_LONG")
	SearchTooLong,
	@SerialName("INVALID_IDEMPOTENCY_KEY")
	InvalidIdempotencyKey,
	@SerialName("IDEMPOTENCY_NOT_ALLOWED")
	IdempotencyNotAllowed,
	@SerialName("INVALID_OPERATION_ID")
	InvalidOperationId,
	@SerialName("OPERATION_ID_REUSED")
	OperationIdReused,
	@SerialName("OPERATION_OUTCOME_NOT_FOUND")
	OperationOutcomeNotFound,
	@SerialName("VAULT_KEY_SUPERSEDED")
	VaultKeySuperseded,
	@SerialName("ALREADY_VAULT_MEMBER")
	AlreadyVaultMember,
	@SerialName("RECENT_SIGN_IN_REQUIRED")
	RecentSignInRequired,
	@SerialName("ACCOUNT_LOCKED")
	AccountLocked,
}

@Serializable
data class FilledValue(
	val text: String,
	val value: PageValue,
) {
	override fun toString() = "FilledValue"
}

@Serializable
data class FormDraft(
	val content: String,
	val place: DraftPlace,
	val vaultId: String,
) {
	override fun toString() = "FormDraft"
}

@Serializable
data class FormerMember(
	val handled: Long,
	val name: String,
	val passwords: List<SeenPassword>,
	val userId: String,
	val vaults: List<EndedAccess>,
) {
	override fun toString() = "FormerMember"
}

@Serializable
data class GivenAccess(
	val refused: RuntimeErrorCode?,
	val userId: String,
	val vaultId: String,
) {
	override fun toString() = "GivenAccess"
}

@Serializable
data class HitReason(
	val after: String,
	val before: String,
	val found: String,
) {
	override fun toString() = "HitReason"
}

@Serializable
data class IdentityItemData(
	val addresses: List<Address> = emptyList(),
	val customFields: List<CustomField> = emptyList(),
	val dateOfBirth: String? = null,
	val driversLicense: String? = null,
	val email: String? = null,
	val firstName: String? = null,
	val identityCardNumber: String? = null,
	val lastName: String? = null,
	val middleName: String? = null,
	val notes: String? = null,
	val passportNumber: String? = null,
	val phoneNumbers: List<PhoneNumber> = emptyList(),
	val ssn: String? = null,
	val tags: List<String> = emptyList(),
	val title: String,
	val totpAccountName: String? = null,
	val totpAlgorithm: TotpAlgorithm? = null,
	val totpDigits: Int? = null,
	val totpIssuer: String? = null,
	val totpPeriod: Long? = null,
	val totpSecret: String? = null,
) {
	override fun toString() = "IdentityItemData"
}

@Serializable
data class ImportUpload(
	val claimedIds: List<String>,
	val deflated: Boolean,
	val isShared: Boolean,
	val retry: Boolean,
	val size: Long,
) {
	override fun toString() = "ImportUpload"
}

@Serializable
enum class InvitationAdminAction {
	@SerialName("cancel")
	Cancel,
	@SerialName("resend")
	Resend,
}

@Serializable
enum class InvitationStatus {
	@SerialName("pending")
	Pending,
	@SerialName("accepted")
	Accepted,
	@SerialName("declined")
	Declined,
	@SerialName("expired")
	Expired,
}

@Serializable
sealed interface ItemAuthor {
	@Serializable
	@SerialName("you")
	data object You : ItemAuthor

	@Serializable
	@SerialName("member")
	data class Member(
		val name: String,
	) : ItemAuthor {
		override fun toString() = "Member"
	}

	@Serializable
	@SerialName("formerMember")
	data object FormerMember : ItemAuthor
}

@Serializable
enum class ItemCategory {
	@SerialName("login")
	Login,
	@SerialName("secure-note")
	SecureNote,
	@SerialName("credit-card")
	CreditCard,
	@SerialName("identity")
	Identity,
	@SerialName("authenticator")
	Authenticator,
}

@Serializable
sealed interface ItemDetail {
	@Serializable
	@SerialName("text")
	data class Text(
		val value: String,
	) : ItemDetail {
		override fun toString() = "Text"
	}

	@Serializable
	@SerialName("cardEnd")
	data class CardEnd(
		val value: String,
	) : ItemDetail {
		override fun toString() = "CardEnd"
	}

	@Serializable
	@SerialName("secureNote")
	data object SecureNote : ItemDetail
}

@Serializable
enum class ItemDraftField {
	@SerialName("title")
	Title,
	@SerialName("cardNumber")
	CardNumber,
	@SerialName("expiryDate")
	ExpiryDate,
	@SerialName("dateOfBirth")
	DateOfBirth,
	@SerialName("totpSecret")
	TotpSecret,
}

@Serializable
data class ItemDuplicateGuard(
	val accountId: String,
	val incarnationId: String,
	val lockEpoch: String,
	val source: DuplicateSourceGuard,
	val sourceItemId: String,
	val vaultId: String,
) {
	override fun toString() = "ItemDuplicateGuard"
}

@Serializable
data class ItemEditGuard(
	val contentId: String,
	val itemId: String,
	val vaultId: String,
) {
	override fun toString() = "ItemEditGuard"
}

@Serializable
sealed interface ItemHeading {
	@Serializable
	@SerialName("inVault")
	data class InVault(
		val vaultId: String,
	) : ItemHeading {
		override fun toString() = "InVault"
	}

	@Serializable
	@SerialName("letter")
	data class Letter(
		val letter: String,
	) : ItemHeading {
		override fun toString() = "Letter"
	}

	@Serializable
	@SerialName("today")
	data object Today : ItemHeading

	@Serializable
	@SerialName("yesterday")
	data object Yesterday : ItemHeading

	@Serializable
	@SerialName("lastWeek")
	data object LastWeek : ItemHeading

	@Serializable
	@SerialName("month")
	data class Month(
		val isNow: Boolean,
		val month: Long,
		val year: Int,
	) : ItemHeading {
		override fun toString() = "Month"
	}

	@Serializable
	@SerialName("neverUsed")
	data object NeverUsed : ItemHeading
}

@Serializable
data class ItemHit(
	val item: ListedItem,
	val reason: HitReason? = null,
) {
	override fun toString() = "ItemHit"
}

@Serializable
data class ItemListProjection(
	val accountId: String,
	val sections: List<ItemSection>,
	val sorting: ItemSorting,
	val unreadable: Long,
	val usedSections: Long,
) {
	override fun toString() = "ItemListProjection"
}

@Serializable
sealed interface ItemPlace {
	@Serializable
	@SerialName("everything")
	data object Everything : ItemPlace

	@Serializable
	@SerialName("favorites")
	data object Favorites : ItemPlace

	@Serializable
	@SerialName("vault")
	data class Vault(
		val vaultId: String,
	) : ItemPlace {
		override fun toString() = "Vault"
	}

	@Serializable
	@SerialName("tag")
	data class Tag(
		val tag: String,
	) : ItemPlace {
		override fun toString() = "Tag"
	}

	@Serializable
	@SerialName("trash")
	data object Trash : ItemPlace
}

@Serializable
data class ItemPlacesProjection(
	val accountId: String,
	val itemCount: Long,
	val nextVaultColor: VaultColor,
	val recentVaultIds: List<String>,
	val tags: List<TagLook>,
	val unsaved: List<UnsavedChange> = emptyList(),
	val vaults: List<VaultProjection>,
) {
	override fun toString() = "ItemPlacesProjection"
}

@Serializable
data class ItemProjection(
	val accountId: String,
	val attachments: List<AttachmentProjection> = emptyList(),
	val changedBy: ItemAuthor,
	val createdAt: String,
	val data: PublicItemDraft,
	val deletedAt: String? = null,
	val duplicateSourceGuard: ItemDuplicateGuard? = null,
	val editGuard: ItemEditGuard? = null,
	val favorite: Boolean,
	val hasTotp: Boolean = false,
	val itemId: String,
	val ownVersion: OwnVersion? = null,
	val status: ItemProjectionStatus,
	val unsaved: UnsavedMark? = null,
	val updatedAt: String,
	val vaultId: String,
) {
	override fun toString() = "ItemProjection"
}

@Serializable
enum class ItemProjectionStatus {
	@SerialName("pending")
	Pending,
	@SerialName("authoritative")
	Authoritative,
	@SerialName("failed")
	Failed,
}

@Serializable
data class ItemSearchResult(
	val deleted: List<ListedItem>,
	val elsewhere: List<ItemHit>,
	val elsewhereCount: Long,
	val here: List<ItemHit>,
	val hereCount: Long,
	val isPlaceMeant: Boolean,
	val marked: String,
	val near: List<ListedItem>,
	val tags: List<String>,
	val vaults: List<VaultHit>,
) {
	override fun toString() = "ItemSearchResult"
}

@Serializable
data class ItemSection(
	val heading: ItemHeading? = null,
	val items: List<ListedItem>,
) {
	override fun toString() = "ItemSection"
}

@Serializable
enum class ItemSorting {
	@SerialName("byVault")
	ByVault,
	@SerialName("byUse")
	ByUse,
	@SerialName("byName")
	ByName,
	@SerialName("byChange")
	ByChange,
}

@Serializable
enum class ItemStep {
	@SerialName("username")
	Username,
	@SerialName("password")
	Password,
	@SerialName("code")
	Code,
	@SerialName("number")
	Number,
	@SerialName("expiry")
	Expiry,
	@SerialName("cvv")
	Cvv,
	@SerialName("note")
	Note,
	@SerialName("postalAddress")
	PostalAddress,
	@SerialName("address")
	Address,
}

@Serializable
data class ItemSuggestions(
	val firstName: String? = null,
	val lastName: String? = null,
	val title: String? = null,
	val usernames: List<String>,
	val website: String? = null,
) {
	override fun toString() = "ItemSuggestions"
}

@Serializable
data class KeyWords(
	val de: List<String>,
	val en: List<String>,
) {
	override fun toString() = "KeyWords"
}

@Serializable
data class LeakProgress(
	val checkedAt: String? = null,
	val isOn: Boolean,
	val unchecked: Long,
) {
	override fun toString() = "LeakProgress"
}

@Serializable
data class ListedItem(
	val card: CardScheme? = null,
	val category: ItemCategory,
	val deletedAt: String? = null,
	val detail: ItemDetail? = null,
	val favorite: Boolean,
	val itemId: String,
	val status: ItemProjectionStatus,
	val steps: List<ItemStep>,
	val title: String,
	val vaultId: String,
	val website: String? = null,
) {
	override fun toString() = "ListedItem"
}

@Serializable
data class LocalDataAccount(
	val accountId: String,
	val displayIdentity: AccountDisplayIdentity?,
	val unsentChanges: Long?,
) {
	override fun toString() = "LocalDataAccount"
}

@Serializable
data class LoginForPage(
	val accountId: String,
	val address: String,
	val canAddAddress: Boolean,
	val isExact: Boolean,
	val itemId: String,
	val losesEncryption: Boolean,
	val otherPeople: Long,
	val title: String,
	val userName: String,
	val vaultId: String,
	val vaultName: String,
) {
	override fun toString() = "LoginForPage"
}

@Serializable
data class LoginsForPage(
	val isPortOpen: Boolean = false,
	val logins: List<LoginForPage>,
	val sameHost: List<LoginForPage> = emptyList(),
	val similar: SimilarLogin? = null,
) {
	override fun toString() = "LoginsForPage"
}

@Serializable
data class MadePassword(
	val password: String,
	val usedAt: String,
	val waitsFor: String? = null,
	val website: String? = null,
) {
	override fun toString() = "MadePassword"
}

@Serializable
enum class MyInvitationAction {
	@SerialName("accept")
	Accept,
	@SerialName("decline")
	Decline,
}

@Serializable
data class MyTeamInvitation(
	val expiresAt: String,
	val id: String,
	val invitedBy: String,
	val role: TeamRole,
	val teamId: String,
	val teamName: String,
) {
	override fun toString() = "MyTeamInvitation"
}

@Serializable
data class NamedVaultAccess(
	val name: String,
	val role: VaultRole,
	val vaultId: String,
) {
	override fun toString() = "NamedVaultAccess"
}

@Serializable
data class NewPassword(
	val password: String,
	val recipe: PasswordRecipe,
	val strength: NewPasswordStrength,
) {
	override fun toString() = "NewPassword"
}

@Serializable
enum class NewPasswordStrength {
	@SerialName("weak")
	Weak,
	@SerialName("fair")
	Fair,
	@SerialName("strong")
	Strong,
}

@Serializable
data class NewPhonePasskey(
	val caller: PasskeyCaller,
	val challenge: String,
	val clientDataHash: String?,
	val excluded: List<String>,
	val needsPerson: Boolean,
	val place: PasskeyPlace,
	val rpId: String?,
	val rpName: String,
	val userDisplayName: String,
	val userId: String,
	val userName: String,
) {
	override fun toString() = "NewPhonePasskey"
}

@Serializable
sealed interface ObservationRequest {
	@Serializable
	@SerialName("travelMode")
	data class TravelMode(
		val accountId: String,
	) : ObservationRequest {
		override fun toString() = "TravelMode"
	}

	@Serializable
	@SerialName("writableVaultCatalog")
	data object WritableVaultCatalog : ObservationRequest

	@Serializable
	@SerialName("itemList")
	data class ItemList(
		val accountId: String,
		val place: ItemPlace,
		val sorting: ItemSorting?,
		val utcOffsetMinutes: Int,
	) : ObservationRequest {
		override fun toString() = "ItemList"
	}

	@Serializable
	@SerialName("itemPlaces")
	data class ItemPlaces(
		val accountId: String,
	) : ObservationRequest {
		override fun toString() = "ItemPlaces"
	}

	@Serializable
	@SerialName("passwordReport")
	data class PasswordReport(
		val accountId: String,
	) : ObservationRequest {
		override fun toString() = "PasswordReport"
	}

	@Serializable
	@SerialName("openItem")
	data class OpenItem(
		val accountId: String,
		val itemId: String,
	) : ObservationRequest {
		override fun toString() = "OpenItem"
	}

	@Serializable
	@SerialName("runtimeStatus")
	data class RuntimeStatus(
		val accountId: String?,
	) : ObservationRequest {
		override fun toString() = "RuntimeStatus"
	}
}

@Serializable
data class OfflineStatus(
	val completeAt: String?,
) {
	override fun toString() = "OfflineStatus"
}

@Serializable
data class OpenItemProjection(
	val accountId: String,
	val item: OpenedItem? = null,
) {
	override fun toString() = "OpenItemProjection"
}

@Serializable
data class OpenedItem(
	val apps: List<AppOfLogin> = emptyList(),
	val content: ItemProjection,
	val listed: ListedItem,
) {
	override fun toString() = "OpenedItem"
}

@Serializable
enum class OperationProjectionKind {
	@SerialName("createVault")
	CreateVault,
	@SerialName("updateVault")
	UpdateVault,
	@SerialName("deleteVault")
	DeleteVault,
	@SerialName("createItem")
	CreateItem,
	@SerialName("updateItem")
	UpdateItem,
	@SerialName("setItemFavorite")
	SetItemFavorite,
	@SerialName("trashItem")
	TrashItem,
	@SerialName("restoreItem")
	RestoreItem,
	@SerialName("moveItem")
	MoveItem,
	@SerialName("permanentlyDeleteItem")
	PermanentlyDeleteItem,
	@SerialName("importItems")
	ImportItems,
}

@Serializable
data class OwnShareLink(
	val item: SharedItemName? = null,
	val itemId: String,
	val link: ShareLinkSummary,
) {
	override fun toString() = "OwnShareLink"
}

@Serializable
data class OwnVersion(
	val changedAt: String,
	val data: PublicItemDraft,
	val differs: List<String>,
	val hasTotp: Boolean = false,
	val operationId: String,
) {
	override fun toString() = "OwnVersion"
}

@Serializable
enum class PageValue {
	@SerialName("userName")
	UserName,
	@SerialName("password")
	Password,
	@SerialName("oneTimeCode")
	OneTimeCode,
	@SerialName("cardNumber")
	CardNumber,
	@SerialName("cardName")
	CardName,
	@SerialName("cardCvv")
	CardCvv,
	@SerialName("name")
	Name,
	@SerialName("firstName")
	FirstName,
	@SerialName("lastName")
	LastName,
	@SerialName("email")
	Email,
	@SerialName("phone")
	Phone,
	@SerialName("street")
	Street,
	@SerialName("city")
	City,
	@SerialName("state")
	State,
	@SerialName("postalCode")
	PostalCode,
	@SerialName("country")
	Country,
	@SerialName("dateOfBirth")
	DateOfBirth,
	@SerialName("cardExpiry")
	CardExpiry,
}

@Serializable
data class PasskeyAssertion(
	val authenticatorData: String,
	val clientDataJson: String,
	val credentialId: String,
	val signature: String,
	val userHandle: String,
) {
	override fun toString() = "PasskeyAssertion"
}

@Serializable
sealed interface PasskeyCaller {
	@Serializable
	@SerialName("browser")
	data class Browser(
		val origin: String,
	) : PasskeyCaller {
		override fun toString() = "Browser"
	}

	@Serializable
	@SerialName("app")
	data class App(
		val certificates: List<String>,
		val packageName: String,
	) : PasskeyCaller {
		override fun toString() = "App"
	}

	@Serializable
	@SerialName("system")
	data object System : PasskeyCaller
}

@Serializable
data class PasskeyChoice(
	val accountId: String,
	val credentialId: String? = null,
	val itemId: String? = null,
	val title: String,
	val userName: String,
	val vaultId: String,
	val vaultName: String,
) {
	override fun toString() = "PasskeyChoice"
}

@Serializable
sealed interface PasskeyPlace {
	@Serializable
	@SerialName("login")
	data class Login(
		val itemId: String,
	) : PasskeyPlace {
		override fun toString() = "Login"
	}

	@Serializable
	@SerialName("newLogin")
	data class NewLogin(
		val vaultId: String,
	) : PasskeyPlace {
		override fun toString() = "NewLogin"
	}
}

@Serializable
enum class PasskeyStatus {
	@SerialName("active")
	Active,
	@SerialName("suspect")
	Suspect,
}

@Serializable
enum class PasskeyStatusReason {
	@SerialName("manual")
	Manual,
	@SerialName("unknown-credential")
	UnknownCredential,
	@SerialName("signing-error")
	SigningError,
	@SerialName("other")
	Other,
}

@Serializable
data class PasswordGroup(
	val isAlsoWeak: Boolean,
	val passwords: List<ReportedPassword>,
	val problem: PasswordProblem,
) {
	override fun toString() = "PasswordGroup"
}

@Serializable
data class PasswordHistoryEntry(
	val changedAt: String,
	val password: String,
) {
	override fun toString() = "PasswordHistoryEntry"
}

@Serializable
enum class PasswordProblem {
	@SerialName("leaked")
	Leaked,
	@SerialName("reused")
	Reused,
	@SerialName("weak")
	Weak,
}

@Serializable
sealed interface PasswordRecipe {
	@Serializable
	@SerialName("characters")
	data class Characters(
		val digits: Boolean,
		val length: Int,
		val symbols: Boolean,
	) : PasswordRecipe {
		override fun toString() = "Characters"
	}

	@Serializable
	@SerialName("words")
	data class Words(
		val count: Int,
		val language: WordLanguage,
	) : PasswordRecipe {
		override fun toString() = "Words"
	}
}

@Serializable
data class PasswordReportProjection(
	val accountId: String,
	val formerMembers: List<FormerMember>,
	val groups: List<PasswordGroup>,
	val isRated: Boolean,
	val leaks: LeakProgress,
	val seen: List<ReportedPassword>,
	val toChange: Long,
	val total: Long,
) {
	override fun toString() = "PasswordReportProjection"
}

@Serializable
data class PhoneApp(
	val certificates: List<String>,
	val packageName: String,
) {
	override fun toString() = "PhoneApp"
}

@Serializable
data class PhoneNumber(
	val id: String,
	val label: String,
	val number: String,
) {
	override fun toString() = "PhoneNumber"
}

@Serializable
data class PhonePasskeyUse(
	val caller: PasskeyCaller,
	val challenge: String,
	val clientDataHash: String?,
	val credentialId: String,
	val itemId: String,
	val needsPerson: Boolean,
	val rpId: String?,
) {
	override fun toString() = "PhonePasskeyUse"
}

@Serializable
enum class Protects {
	@SerialName("money")
	Money,
	@SerialName("home")
	Home,
	@SerialName("server")
	Server,
	@SerialName("domain")
	Domain,
	@SerialName("accounts")
	Accounts,
	@SerialName("code")
	Code,
	@SerialName("person")
	Person,
	@SerialName("files")
	Files,
}

@OptIn(ExperimentalSerializationApi::class)
@JsonClassDiscriminator("category")
@Serializable
sealed interface PublicItemDraft {
	@Serializable
	@SerialName("login")
	data class Login(
		val data: PublicLoginItemData,
	) : PublicItemDraft {
		override fun toString() = "Login"
	}

	@Serializable
	@SerialName("secure-note")
	data class SecureNote(
		val data: SecureNoteItemData,
	) : PublicItemDraft {
		override fun toString() = "SecureNote"
	}

	@Serializable
	@SerialName("credit-card")
	data class CreditCard(
		val data: CreditCardItemData,
	) : PublicItemDraft {
		override fun toString() = "CreditCard"
	}

	@Serializable
	@SerialName("identity")
	data class Identity(
		val data: IdentityItemData,
	) : PublicItemDraft {
		override fun toString() = "Identity"
	}

	@Serializable
	@SerialName("authenticator")
	data class Authenticator(
		val data: AuthenticatorItemData,
	) : PublicItemDraft {
		override fun toString() = "Authenticator"
	}
}

@Serializable
data class PublicLoginItemData(
	val customFields: List<CustomField> = emptyList(),
	val note: String? = null,
	val notes: String? = null,
	val passkeys: List<PublicPasskey> = emptyList(),
	val password: String? = null,
	val passwordHistory: List<PasswordHistoryEntry> = emptyList(),
	val tags: List<String> = emptyList(),
	val title: String,
	val totpAccountName: String? = null,
	val totpAlgorithm: TotpAlgorithm? = null,
	val totpDigits: Int? = null,
	val totpIssuer: String? = null,
	val totpPeriod: Long? = null,
	val totpSecret: String? = null,
	val url: String? = null,
	val urls: List<String> = emptyList(),
	val username: String? = null,
) {
	override fun toString() = "PublicLoginItemData"
}

@Serializable
data class PublicPasskey(
	val algorithm: Int,
	val createdAt: String,
	val credentialId: String,
	val lastUsedAt: String? = null,
	val publicKey: String,
	val rpId: String,
	val rpName: String,
	val signCount: Long,
	val status: PasskeyStatus? = null,
	val statusReason: PasskeyStatusReason? = null,
	val statusUpdatedAt: String? = null,
	val transports: List<String>,
	val userDisplayName: String,
	val userHandle: String,
	val userName: String,
) {
	override fun toString() = "PublicPasskey"
}

@Serializable
data class ReportedPassword(
	val item: ListedItem,
	val length: Long,
	val protects: Protects? = null,
	val sameAs: String? = null,
	val since: String,
) {
	override fun toString() = "ReportedPassword"
}

@Serializable
data class RuntimeError(
	val code: RuntimeErrorCode,
	val message: String,
	val teamPageProblem: TeamPageProblem? = null,
) {
	override fun toString() = "RuntimeError"
}

@Serializable
enum class RuntimeErrorCode {
	@SerialName("RUNTIME_CLOSED")
	RuntimeClosed,
	@SerialName("CANCELLED")
	Cancelled,
	@SerialName("ACCOUNT_MISSING")
	AccountMissing,
	@SerialName("AUTHENTICATION_REQUIRED")
	AuthenticationRequired,
	@SerialName("AUTHENTICATION_UNAVAILABLE")
	AuthenticationUnavailable,
	@SerialName("CREDENTIAL_UNAVAILABLE")
	CredentialUnavailable,
	@SerialName("STORAGE_UNAVAILABLE")
	StorageUnavailable,
	@SerialName("RETRYABLE_TRANSPORT")
	RetryableTransport,
	@SerialName("VERSION_EVIDENCE_UNAVAILABLE")
	VersionEvidenceUnavailable,
	@SerialName("AUTHORITY_MISSING")
	AuthorityMissing,
	@SerialName("ACCESS_DENIED")
	AccessDenied,
	@SerialName("READ_ONLY")
	ReadOnly,
	@SerialName("SIZE_REJECTED")
	SizeRejected,
	@SerialName("SOURCE_FAILURE")
	SourceFailure,
	@SerialName("SINK_FAILURE")
	SinkFailure,
	@SerialName("INVARIANT_VIOLATION")
	InvariantViolation,
	@SerialName("RECIPIENT_KEY_CHANGED")
	RecipientKeyChanged,
	@SerialName("CREDENTIALS_REJECTED")
	CredentialsRejected,
	@SerialName("MASTER_PASSWORD_UNCHANGED")
	MasterPasswordUnchanged,
	@SerialName("ACCOUNT_LOCKED")
	AccountLocked,
	@SerialName("ACCOUNT_DELETED")
	AccountDeleted,
	@SerialName("NOT_APPLIED")
	NotApplied,
	@SerialName("OUTCOME_UNKNOWN")
	OutcomeUnknown,
	@SerialName("RATE_LIMITED")
	RateLimited,
	@SerialName("CONNECTION_REQUIRED")
	ConnectionRequired,
	@SerialName("SERVER_CLOSED")
	ServerClosed,
	@SerialName("SERVER_KEY_MISMATCH")
	ServerKeyMismatch,
	@SerialName("SERVER_NAME_UNKNOWN")
	ServerNameUnknown,
	@SerialName("VAULT_KEY_SUPERSEDED")
	VaultKeySuperseded,
	@SerialName("VAULT_MEMBERS_CHANGED")
	VaultMembersChanged,
	@SerialName("VAULT_HAS_CHANGED")
	VaultHasChanged,
	@SerialName("VAULT_KEY_UNCONFIRMED")
	VaultKeyUnconfirmed,
	@SerialName("TRAVEL_MODE_ON")
	TravelModeOn,
	@SerialName("VAULT_NOT_CREATED")
	VaultNotCreated,
	@SerialName("FILE_TOO_LARGE")
	FileTooLarge,
	@SerialName("FILE_LIMIT_REACHED")
	FileLimitReached,
}

@Serializable
sealed interface RuntimeOutcome {
	@Serializable
	@SerialName("succeeded")
	data class Succeeded(
		val value: RuntimeResponse,
	) : RuntimeOutcome {
		override fun toString() = "Succeeded"
	}

	@Serializable
	@SerialName("failed")
	data class Failed(
		val value: RuntimeError,
	) : RuntimeOutcome {
		override fun toString() = "Failed"
	}
}

@Serializable
sealed interface RuntimeProjection {
	@Serializable
	@SerialName("travelMode")
	data class TravelMode(
		val value: TravelModeProjection,
	) : RuntimeProjection {
		override fun toString() = "TravelMode"
	}

	@Serializable
	@SerialName("writableVaultCatalog")
	data class WritableVaultCatalog(
		val value: WritableVaultCatalogProjection,
	) : RuntimeProjection {
		override fun toString() = "WritableVaultCatalog"
	}

	@Serializable
	@SerialName("itemList")
	data class ItemList(
		val value: ItemListProjection,
	) : RuntimeProjection {
		override fun toString() = "ItemList"
	}

	@Serializable
	@SerialName("itemPlaces")
	data class ItemPlaces(
		val value: ItemPlacesProjection,
	) : RuntimeProjection {
		override fun toString() = "ItemPlaces"
	}

	@Serializable
	@SerialName("passwordReport")
	data class PasswordReport(
		val value: PasswordReportProjection,
	) : RuntimeProjection {
		override fun toString() = "PasswordReport"
	}

	@Serializable
	@SerialName("openItem")
	data class OpenItem(
		val value: OpenItemProjection,
	) : RuntimeProjection {
		override fun toString() = "OpenItem"
	}

	@Serializable
	@SerialName("runtimeStatus")
	data class RuntimeStatus(
		val value: RuntimeStatusProjection,
	) : RuntimeProjection {
		override fun toString() = "RuntimeStatus"
	}
}

@Serializable
sealed interface RuntimeRequest {
	@Serializable
	@SerialName("giveAccess")
	data class GiveAccess(
		val accountId: String,
		val userIds: List<String>,
		val vaults: List<VaultAccess>,
	) : RuntimeRequest {
		override fun toString() = "GiveAccess"
	}

	@Serializable
	@SerialName("dismissWaitingVault")
	data class DismissWaitingVault(
		val accountId: String,
		val userId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "DismissWaitingVault"
	}

	@Serializable
	@SerialName("hideFormerMember")
	data class HideFormerMember(
		val accountId: String,
		val userId: String,
	) : RuntimeRequest {
		override fun toString() = "HideFormerMember"
	}

	@Serializable
	@SerialName("readKeyWords")
	data class ReadKeyWords(
		val accountId: String,
		val userId: String?,
	) : RuntimeRequest {
		override fun toString() = "ReadKeyWords"
	}

	@Serializable
	@SerialName("updateTeamMemberRole")
	data class UpdateTeamMemberRole(
		val accountId: String,
		val role: TeamRole,
		val teamId: String,
		val userId: String,
	) : RuntimeRequest {
		override fun toString() = "UpdateTeamMemberRole"
	}

	@Serializable
	@SerialName("leaveTeam")
	data class LeaveTeam(
		val accountId: String,
		val teamId: String,
	) : RuntimeRequest {
		override fun toString() = "LeaveTeam"
	}

	@Serializable
	@SerialName("removeTeamMember")
	data class RemoveTeamMember(
		val accountId: String,
		val lockAccount: Boolean,
		val teamId: String,
		val userId: String,
	) : RuntimeRequest {
		override fun toString() = "RemoveTeamMember"
	}

	@Serializable
	@SerialName("unlockAccount")
	data class UnlockAccount(
		val accountId: String,
		val teamId: String,
		val userId: String,
	) : RuntimeRequest {
		override fun toString() = "UnlockAccount"
	}

	@Serializable
	@SerialName("removeVaultMember")
	data class RemoveVaultMember(
		val accountId: String,
		val userId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "RemoveVaultMember"
	}

	@Serializable
	@SerialName("replaceVaultKey")
	data class ReplaceVaultKey(
		val acceptedUnreadable: Long,
		val accountId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "ReplaceVaultKey"
	}

	@Serializable
	@SerialName("confirmVaultKey")
	data class ConfirmVaultKey(
		val accountId: String,
		val keyId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "ConfirmVaultKey"
	}

	@Serializable
	@SerialName("confirmVaultMembers")
	data class ConfirmVaultMembers(
		val accountId: String,
		val userIds: List<String>,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "ConfirmVaultMembers"
	}

	@Serializable
	@SerialName("listMyTeamInvitations")
	data class ListMyTeamInvitations(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ListMyTeamInvitations"
	}

	@Serializable
	@SerialName("acceptMyTeamInvitation")
	data class AcceptMyTeamInvitation(
		val accountId: String,
		val invitationId: String,
		val linkToken: String?,
	) : RuntimeRequest {
		override fun toString() = "AcceptMyTeamInvitation"
	}

	@Serializable
	@SerialName("declineMyTeamInvitation")
	data class DeclineMyTeamInvitation(
		val accountId: String,
		val invitationId: String,
		val linkToken: String?,
	) : RuntimeRequest {
		override fun toString() = "DeclineMyTeamInvitation"
	}

	@Serializable
	@SerialName("createTeamInvitation")
	data class CreateTeamInvitation(
		val accountId: String,
		val email: String,
		val role: TeamRole,
		val teamId: String,
		val vaults: List<VaultAccess>,
	) : RuntimeRequest {
		override fun toString() = "CreateTeamInvitation"
	}

	@Serializable
	@SerialName("setTeamInvitationVaults")
	data class SetTeamInvitationVaults(
		val accountId: String,
		val invitationId: String,
		val teamId: String,
		val vaults: List<VaultAccess>,
	) : RuntimeRequest {
		override fun toString() = "SetTeamInvitationVaults"
	}

	@Serializable
	@SerialName("cancelTeamInvitation")
	data class CancelTeamInvitation(
		val accountId: String,
		val invitationId: String,
		val teamId: String,
	) : RuntimeRequest {
		override fun toString() = "CancelTeamInvitation"
	}

	@Serializable
	@SerialName("resendTeamInvitation")
	data class ResendTeamInvitation(
		val accountId: String,
		val invitationId: String,
		val teamId: String,
	) : RuntimeRequest {
		override fun toString() = "ResendTeamInvitation"
	}

	@Serializable
	@SerialName("readTeamPage")
	data class ReadTeamPage(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadTeamPage"
	}

	@Serializable
	@SerialName("readCurrentUser")
	data class ReadCurrentUser(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadCurrentUser"
	}

	@Serializable
	@SerialName("changeName")
	data class ChangeName(
		val accountId: String,
		val name: String,
	) : RuntimeRequest {
		override fun toString() = "ChangeName"
	}

	@Serializable
	@SerialName("checkEmergencyKit")
	data class CheckEmergencyKit(
		val accountId: String,
		val lastCharacters: String,
	) : RuntimeRequest {
		override fun toString() = "CheckEmergencyKit"
	}

	@Serializable
	@SerialName("makePassword")
	data class MakePassword(
		val recipe: PasswordRecipe,
	) : RuntimeRequest {
		override fun toString() = "MakePassword"
	}

	@Serializable
	@SerialName("ratePassword")
	data class RatePassword(
		val password: String,
	) : RuntimeRequest {
		override fun toString() = "RatePassword"
	}

	@Serializable
	@SerialName("writeEmergencyKit")
	data class WriteEmergencyKit(
		val kit: EmergencyKit,
	) : RuntimeRequest {
		override fun toString() = "WriteEmergencyKit"
	}

	@Serializable
	@SerialName("readServerCode")
	data class ReadServerCode(
		val text: String,
	) : RuntimeRequest {
		override fun toString() = "ReadServerCode"
	}

	@Serializable
	@SerialName("readEmergencyKit")
	data class ReadEmergencyKit(
		val text: String,
	) : RuntimeRequest {
		override fun toString() = "ReadEmergencyKit"
	}

	@Serializable
	@SerialName("readServerRoutes")
	data class ReadServerRoutes(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadServerRoutes"
	}

	@Serializable
	@SerialName("inspectServerRoute")
	data class InspectServerRoute(
		val accountId: String,
		val address: String,
	) : RuntimeRequest {
		override fun toString() = "InspectServerRoute"
	}

	@Serializable
	@SerialName("changeServerRoute")
	data class ChangeServerRoute(
		val accountId: String,
		val address: String,
		val remove: Boolean,
	) : RuntimeRequest {
		override fun toString() = "ChangeServerRoute"
	}

	@Serializable
	@SerialName("readDeviceSessions")
	data class ReadDeviceSessions(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadDeviceSessions"
	}

	@Serializable
	@SerialName("renameDeviceSession")
	data class RenameDeviceSession(
		val accountId: String,
		val deviceName: String,
		val sessionId: String,
	) : RuntimeRequest {
		override fun toString() = "RenameDeviceSession"
	}

	@Serializable
	@SerialName("revokeDeviceSession")
	data class RevokeDeviceSession(
		val accountId: String,
		val sessionId: String,
	) : RuntimeRequest {
		override fun toString() = "RevokeDeviceSession"
	}

	@Serializable
	@SerialName("readTeamMemberAccess")
	data class ReadTeamMemberAccess(
		val accountId: String,
		val userId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadTeamMemberAccess"
	}

	@Serializable
	@SerialName("updateTeam")
	data class UpdateTeam(
		val accountId: String,
		val name: String,
		val teamId: String,
	) : RuntimeRequest {
		override fun toString() = "UpdateTeam"
	}

	@Serializable
	@SerialName("updateVaultMemberRole")
	data class UpdateVaultMemberRole(
		val accountId: String,
		val role: VaultRole,
		val userId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "UpdateVaultMemberRole"
	}

	@Serializable
	@SerialName("setTeamImage")
	data class SetTeamImage(
		val accountId: String,
		val image: String,
		val teamId: String,
	) : RuntimeRequest {
		override fun toString() = "SetTeamImage"
	}

	@Serializable
	@SerialName("removeTeamImage")
	data class RemoveTeamImage(
		val accountId: String,
		val teamId: String,
	) : RuntimeRequest {
		override fun toString() = "RemoveTeamImage"
	}

	@Serializable
	@SerialName("setVaultImage")
	data class SetVaultImage(
		val accountId: String,
		val image: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "SetVaultImage"
	}

	@Serializable
	@SerialName("removeVaultImage")
	data class RemoveVaultImage(
		val accountId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "RemoveVaultImage"
	}

	@Serializable
	@SerialName("convertVaultType")
	data class ConvertVaultType(
		val accountId: String,
		val vaultId: String,
		val vaultType: CreateVaultType,
	) : RuntimeRequest {
		override fun toString() = "ConvertVaultType"
	}

	@Serializable
	@SerialName("disableTravelMode")
	data class DisableTravelMode(
		val accountId: String,
		val masterPassword: String,
	) : RuntimeRequest {
		override fun toString() = "DisableTravelMode"
	}

	@Serializable
	@SerialName("enableTravelMode")
	data class EnableTravelMode(
		val accountId: String,
		val stayingVaultIds: List<String>,
	) : RuntimeRequest {
		override fun toString() = "EnableTravelMode"
	}

	@Serializable
	@SerialName("inspectLocalData")
	data object InspectLocalData : RuntimeRequest

	@Serializable
	@SerialName("resetLocalData")
	data object ResetLocalData : RuntimeRequest

	@Serializable
	@SerialName("saveUnsavedChange")
	data class SaveUnsavedChange(
		val accountId: String,
		val operationId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "SaveUnsavedChange"
	}

	@Serializable
	@SerialName("dismissUnsavedChange")
	data class DismissUnsavedChange(
		val accountId: String,
		val operationId: String,
	) : RuntimeRequest {
		override fun toString() = "DismissUnsavedChange"
	}

	@Serializable
	@SerialName("saveNewerItems")
	data class SaveNewerItems(
		val accountId: String,
		val vaultId: String? = null,
	) : RuntimeRequest {
		override fun toString() = "SaveNewerItems"
	}

	@Serializable
	@SerialName("chooseVersion")
	data class ChooseVersion(
		val accountId: String,
		val guard: ItemEditGuard,
		val keep: VersionToKeep,
		val operationId: String,
	) : RuntimeRequest {
		override fun toString() = "ChooseVersion"
	}

	@Serializable
	@SerialName("suggestVaultIcon")
	data class SuggestVaultIcon(
		val name: String,
	) : RuntimeRequest {
		override fun toString() = "SuggestVaultIcon"
	}

	@Serializable
	@SerialName("confirmServerKey")
	data class ConfirmServerKey(
		val address: String,
	) : RuntimeRequest {
		override fun toString() = "ConfirmServerKey"
	}

	@Serializable
	@SerialName("findServer")
	data class FindServer(
		val address: String,
		val insecureTransportConfirmed: Boolean,
	) : RuntimeRequest {
		override fun toString() = "FindServer"
	}

	@Serializable
	@SerialName("readSecretKeyHint")
	data class ReadSecretKeyHint(
		val email: String,
		val insecureTransportConfirmed: Boolean,
		val serverUrl: String,
	) : RuntimeRequest {
		override fun toString() = "ReadSecretKeyHint"
	}

	@Serializable
	@SerialName("signIn")
	data class SignIn(
		val email: String,
		val insecureTransportConfirmed: Boolean,
		val masterPassword: String,
		val secretKey: String,
		val serverUrl: String,
	) : RuntimeRequest {
		override fun toString() = "SignIn"
	}

	@Serializable
	@SerialName("sendRecoveryCode")
	data class SendRecoveryCode(
		val email: String,
		val insecureTransportConfirmed: Boolean,
		val serverUrl: String,
	) : RuntimeRequest {
		override fun toString() = "SendRecoveryCode"
	}

	@Serializable
	@SerialName("verifyRecovery")
	data class VerifyRecovery(
		val code: String,
		val email: String,
		val insecureTransportConfirmed: Boolean,
		val serverUrl: String,
	) : RuntimeRequest {
		override fun toString() = "VerifyRecovery"
	}

	@Serializable
	@SerialName("prepareRecovery")
	data class PrepareRecovery(
		val recoveryKey: String,
	) : RuntimeRequest {
		override fun toString() = "PrepareRecovery"
	}

	@Serializable
	@SerialName("recoverAccount")
	data class RecoverAccount(
		val newMasterPassword: String,
	) : RuntimeRequest {
		override fun toString() = "RecoverAccount"
	}

	@Serializable
	@SerialName("discardAccountSetup")
	data object DiscardAccountSetup : RuntimeRequest

	@Serializable
	@SerialName("prepareAccountKey")
	data class PrepareAccountKey(
		val accountId: String,
		val currentMasterPassword: String,
		val kind: AccountKeyKind,
	) : RuntimeRequest {
		override fun toString() = "PrepareAccountKey"
	}

	@Serializable
	@SerialName("prepareEmailChange")
	data class PrepareEmailChange(
		val accountId: String,
		val currentMasterPassword: String,
		val newEmail: String,
	) : RuntimeRequest {
		override fun toString() = "PrepareEmailChange"
	}

	@Serializable
	@SerialName("changeCredentials")
	data class ChangeCredentials(
		val accountId: String,
		val change: CredentialChange,
		val currentMasterPassword: String,
	) : RuntimeRequest {
		override fun toString() = "ChangeCredentials"
	}

	@Serializable
	@SerialName("biometricAvailability")
	data class BiometricAvailability(
		val accountIds: List<String>,
	) : RuntimeRequest {
		override fun toString() = "BiometricAvailability"
	}

	@Serializable
	@SerialName("setBiometricEnabled")
	data class SetBiometricEnabled(
		val accountId: String,
		val enabled: Boolean,
	) : RuntimeRequest {
		override fun toString() = "SetBiometricEnabled"
	}

	@Serializable
	@SerialName("biometricUnlock")
	data class BiometricUnlock(
		val accountId: String,
		val promptMessage: String,
	) : RuntimeRequest {
		override fun toString() = "BiometricUnlock"
	}

	@Serializable
	@SerialName("setMasterPasswordReentryPeriod")
	data class SetMasterPasswordReentryPeriod(
		val periodMs: String,
	) : RuntimeRequest {
		override fun toString() = "SetMasterPasswordReentryPeriod"
	}

	@Serializable
	@SerialName("localSecuritySettings")
	data class LocalSecuritySettings(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "LocalSecuritySettings"
	}

	@Serializable
	@SerialName("setInactivityTimeout")
	data class SetInactivityTimeout(
		val accountId: String,
		val timeoutMs: String,
	) : RuntimeRequest {
		override fun toString() = "SetInactivityTimeout"
	}

	@Serializable
	@SerialName("recordActivity")
	data class RecordActivity(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "RecordActivity"
	}

	@Serializable
	@SerialName("recheckDevice")
	data object RecheckDevice : RuntimeRequest

	@Serializable
	@SerialName("appLeft")
	data class AppLeft(
		val awaitsAnswer: Boolean,
	) : RuntimeRequest {
		override fun toString() = "AppLeft"
	}

	@Serializable
	@SerialName("networkReturned")
	data object NetworkReturned : RuntimeRequest

	@Serializable
	@SerialName("setLanguage")
	data class SetLanguage(
		val language: WordLanguage,
	) : RuntimeRequest {
		override fun toString() = "SetLanguage"
	}

	@Serializable
	@SerialName("quickUnlockAccounts")
	data class QuickUnlockAccounts(
		val accountIds: List<String>,
		val masterPassword: String,
	) : RuntimeRequest {
		override fun toString() = "QuickUnlockAccounts"
	}

	@Serializable
	@SerialName("quickUnlock")
	data class QuickUnlock(
		val accountId: String,
		val masterPassword: String,
	) : RuntimeRequest {
		override fun toString() = "QuickUnlock"
	}

	@Serializable
	@SerialName("lock")
	data class Lock(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "Lock"
	}

	@Serializable
	@SerialName("removeAccount")
	data class RemoveAccount(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "RemoveAccount"
	}

	@Serializable
	@SerialName("deleteAccount")
	data class DeleteAccount(
		val accountId: String,
		val confirmEmail: String,
		val masterPassword: String,
	) : RuntimeRequest {
		override fun toString() = "DeleteAccount"
	}

	@Serializable
	@SerialName("deleteVault")
	data class DeleteVault(
		val accountId: String,
		val items: Long,
		val trashed: Long,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "DeleteVault"
	}

	@Serializable
	@SerialName("updateVault")
	data class UpdateVault(
		val accountId: String,
		val color: VaultColor? = null,
		val icon: VaultTextPatch,
		val name: String?,
		val shortForm: VaultTextPatch? = null,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "UpdateVault"
	}

	@Serializable
	@SerialName("createVault")
	data class CreateVault(
		val accountId: String,
		val color: VaultColor? = null,
		val icon: String,
		val name: String,
		val shortForm: String? = null,
		val vaultType: CreateVaultType,
	) : RuntimeRequest {
		override fun toString() = "CreateVault"
	}

	@Serializable
	@SerialName("createItem")
	data class CreateItem(
		val accountId: String,
		val draft: EditableItemDraft,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "CreateItem"
	}

	@Serializable
	@SerialName("updateItem")
	data class UpdateItem(
		val accountId: String,
		val draft: EditableItemDraft,
		val guard: ItemEditGuard,
		val itemId: String,
		val removedPasskeys: List<String> = emptyList(),
		val targetVaultId: String? = null,
	) : RuntimeRequest {
		override fun toString() = "UpdateItem"
	}

	@Serializable
	@SerialName("keepDraft")
	data class KeepDraft(
		val accountId: String,
		val content: String,
		val place: DraftPlace,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "KeepDraft"
	}

	@Serializable
	@SerialName("readDraft")
	data class ReadDraft(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadDraft"
	}

	@Serializable
	@SerialName("dropDraft")
	data class DropDraft(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "DropDraft"
	}

	@Serializable
	@SerialName("countVaultItems")
	data class CountVaultItems(
		val accountId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "CountVaultItems"
	}

	@Serializable
	@SerialName("checkItemDraft")
	data class CheckItemDraft(
		val accountId: String,
		val draft: EditableItemDraft,
		val guard: ItemEditGuard,
	) : RuntimeRequest {
		override fun toString() = "CheckItemDraft"
	}

	@Serializable
	@SerialName("findLogins")
	data class FindLogins(
		val address: String,
	) : RuntimeRequest {
		override fun toString() = "FindLogins"
	}

	@Serializable
	@SerialName("fillIn")
	data class FillIn(
		val accountId: String,
		val address: String,
		val isForeign: Boolean,
		val itemId: String,
		val place: String?,
		val wanted: List<PageValue>,
	) : RuntimeRequest {
		override fun toString() = "FillIn"
	}

	@Serializable
	@SerialName("findWhatToSave")
	data class FindWhatToSave(
		val accountId: String?,
		val page: String,
		val typed: TypedLogin,
	) : RuntimeRequest {
		override fun toString() = "FindWhatToSave"
	}

	@Serializable
	@SerialName("setLoginPassword")
	data class SetLoginPassword(
		val accountId: String,
		val itemId: String,
		val password: String,
	) : RuntimeRequest {
		override fun toString() = "SetLoginPassword"
	}

	@Serializable
	@SerialName("findLoginsForApp")
	data class FindLoginsForApp(
		val app: PhoneApp,
	) : RuntimeRequest {
		override fun toString() = "FindLoginsForApp"
	}

	@Serializable
	@SerialName("fillInApp")
	data class FillInApp(
		val accountId: String,
		val app: PhoneApp,
		val isForeign: Boolean,
		val itemId: String,
		val wanted: List<PageValue>,
	) : RuntimeRequest {
		override fun toString() = "FillInApp"
	}

	@Serializable
	@SerialName("findWhatToSaveForApp")
	data class FindWhatToSaveForApp(
		val accountId: String?,
		val app: PhoneApp,
		val password: String,
		val userName: String,
	) : RuntimeRequest {
		override fun toString() = "FindWhatToSaveForApp"
	}

	@Serializable
	@SerialName("rememberLoginApp")
	data class RememberLoginApp(
		val accountId: String,
		val app: PhoneApp,
		val itemId: String,
		val name: String,
	) : RuntimeRequest {
		override fun toString() = "RememberLoginApp"
	}

	@Serializable
	@SerialName("forgetLoginApp")
	data class ForgetLoginApp(
		val accountId: String,
		val itemId: String,
		val packageName: String,
	) : RuntimeRequest {
		override fun toString() = "ForgetLoginApp"
	}

	@Serializable
	@SerialName("findPhonePasskeys")
	data class FindPhonePasskeys(
		val allowed: List<String>,
		val caller: PasskeyCaller,
		val rpId: String?,
	) : RuntimeRequest {
		override fun toString() = "FindPhonePasskeys"
	}

	@Serializable
	@SerialName("findPhonePasskeyPlaces")
	data class FindPhonePasskeyPlaces(
		val caller: PasskeyCaller,
		val rpId: String?,
		val userName: String,
	) : RuntimeRequest {
		override fun toString() = "FindPhonePasskeyPlaces"
	}

	@Serializable
	@SerialName("usePhonePasskey")
	data class UsePhonePasskey(
		val accountId: String,
		val passkey: PhonePasskeyUse,
	) : RuntimeRequest {
		override fun toString() = "UsePhonePasskey"
	}

	@Serializable
	@SerialName("createPhonePasskey")
	data class CreatePhonePasskey(
		val accountId: String,
		val passkey: NewPhonePasskey,
	) : RuntimeRequest {
		override fun toString() = "CreatePhonePasskey"
	}

	@Serializable
	@SerialName("duplicateItem")
	data class DuplicateItem(
		val accountId: String,
		val sourceGuard: ItemDuplicateGuard,
		val sourceItemId: String,
		val title: String,
	) : RuntimeRequest {
		override fun toString() = "DuplicateItem"
	}

	@Serializable
	@SerialName("setItemFavorite")
	data class SetItemFavorite(
		val accountId: String,
		val favorite: Boolean,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "SetItemFavorite"
	}

	@Serializable
	@SerialName("searchItems")
	data class SearchItems(
		val accountId: String,
		val query: String,
		val vaultId: String?,
	) : RuntimeRequest {
		override fun toString() = "SearchItems"
	}

	@Serializable
	@SerialName("suggestItemValues")
	data class SuggestItemValues(
		val accountId: String,
		val vaultId: String,
		val written: WrittenLine?,
	) : RuntimeRequest {
		override fun toString() = "SuggestItemValues"
	}

	@Serializable
	@SerialName("countTwins")
	data class CountTwins(
		val accountId: String,
		val category: ItemCategory,
		val title: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "CountTwins"
	}

	@Serializable
	@SerialName("countPasswordsSeen")
	data class CountPasswordsSeen(
		val accountId: String,
		val vaultIds: List<String>,
	) : RuntimeRequest {
		override fun toString() = "CountPasswordsSeen"
	}

	@Serializable
	@SerialName("readTotpLink")
	data class ReadTotpLink(
		val link: String,
	) : RuntimeRequest {
		override fun toString() = "ReadTotpLink"
	}

	@Serializable
	@SerialName("readItemValue")
	data class ReadItemValue(
		val accountId: String,
		val itemId: String,
		val step: ItemStep,
	) : RuntimeRequest {
		override fun toString() = "ReadItemValue"
	}

	@Serializable
	@SerialName("noteItemUsed")
	data class NoteItemUsed(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "NoteItemUsed"
	}

	@Serializable
	@SerialName("noteVaultOpened")
	data class NoteVaultOpened(
		val accountId: String,
		val vaultId: String,
	) : RuntimeRequest {
		override fun toString() = "NoteVaultOpened"
	}

	@Serializable
	@SerialName("noteMadePassword")
	data class NoteMadePassword(
		val accountId: String,
		val address: String?,
		val password: String,
		val waitsFor: String?,
	) : RuntimeRequest {
		override fun toString() = "NoteMadePassword"
	}

	@Serializable
	@SerialName("readMadePasswords")
	data class ReadMadePasswords(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ReadMadePasswords"
	}

	@Serializable
	@SerialName("setWebsiteIcons")
	data class SetWebsiteIcons(
		val accountId: String,
		val isOn: Boolean,
	) : RuntimeRequest {
		override fun toString() = "SetWebsiteIcons"
	}

	@Serializable
	@SerialName("setLeakCheck")
	data class SetLeakCheck(
		val accountId: String,
		val isOn: Boolean,
	) : RuntimeRequest {
		override fun toString() = "SetLeakCheck"
	}

	@Serializable
	@SerialName("notePasswordHandled")
	data class NotePasswordHandled(
		val accountId: String,
		val isHandled: Boolean,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "NotePasswordHandled"
	}

	@Serializable
	@SerialName("trashItem")
	data class TrashItem(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "TrashItem"
	}

	@Serializable
	@SerialName("restoreItem")
	data class RestoreItem(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "RestoreItem"
	}

	@Serializable
	@SerialName("moveItem")
	data class MoveItem(
		val accountId: String,
		val itemId: String,
		val targetVaultId: String,
	) : RuntimeRequest {
		override fun toString() = "MoveItem"
	}

	@Serializable
	@SerialName("moveItemToAccount")
	data class MoveItemToAccount(
		val accountId: String,
		val itemId: String,
		val targetAccountId: String,
		val targetVaultId: String,
	) : RuntimeRequest {
		override fun toString() = "MoveItemToAccount"
	}

	@Serializable
	@SerialName("permanentlyDeleteItem")
	data class PermanentlyDeleteItem(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "PermanentlyDeleteItem"
	}

	@Serializable
	@SerialName("createShare")
	data class CreateShare(
		val accountId: String,
		val draft: CreateShareDraft,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "CreateShare"
	}

	@Serializable
	@SerialName("listItemShareLinks")
	data class ListItemShareLinks(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "ListItemShareLinks"
	}

	@Serializable
	@SerialName("listOwnShareLinks")
	data class ListOwnShareLinks(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "ListOwnShareLinks"
	}

	@Serializable
	@SerialName("listShareAccessLogs")
	data class ListShareAccessLogs(
		val accountId: String,
		val itemId: String,
		val linkId: String,
	) : RuntimeRequest {
		override fun toString() = "ListShareAccessLogs"
	}

	@Serializable
	@SerialName("revokeShareLink")
	data class RevokeShareLink(
		val accountId: String,
		val itemId: String,
		val linkId: String,
	) : RuntimeRequest {
		override fun toString() = "RevokeShareLink"
	}

	@Serializable
	@SerialName("renameAttachment")
	data class RenameAttachment(
		val accountId: String,
		val attachmentId: String,
		val name: String,
		val vaultId: String? = null,
	) : RuntimeRequest {
		override fun toString() = "RenameAttachment"
	}

	@Serializable
	@SerialName("deleteAttachment")
	data class DeleteAttachment(
		val accountId: String,
		val attachmentId: String,
		val vaultId: String? = null,
	) : RuntimeRequest {
		override fun toString() = "DeleteAttachment"
	}

	@Serializable
	@SerialName("itemTotp")
	data class ItemTotp(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "ItemTotp"
	}

	@Serializable
	@SerialName("itemTotpKey")
	data class ItemTotpKey(
		val accountId: String,
		val itemId: String,
	) : RuntimeRequest {
		override fun toString() = "ItemTotpKey"
	}

	@Serializable
	@SerialName("downloadAttachment")
	data class DownloadAttachment(
		val accountId: String,
		val attachmentId: String,
	) : RuntimeRequest {
		override fun toString() = "DownloadAttachment"
	}

	@Serializable
	@SerialName("uploadAttachment")
	data class UploadAttachment(
		val accountId: String,
		val contentType: String,
		val fileSize: String,
		val importFile: ImportUpload? = null,
		val itemId: String,
		val name: String,
		val vaultId: String? = null,
	) : RuntimeRequest {
		override fun toString() = "UploadAttachment"
	}
}

@Serializable
sealed interface RuntimeResponse {
	@Serializable
	@SerialName("accessGiven")
	data class AccessGiven(
		val results: List<GivenAccess>,
	) : RuntimeResponse {
		override fun toString() = "AccessGiven"
	}

	@Serializable
	@SerialName("formerMemberHidden")
	data class FormerMemberHidden(
		val userId: String,
	) : RuntimeResponse {
		override fun toString() = "FormerMemberHidden"
	}

	@Serializable
	@SerialName("accountUnlocked")
	data class AccountUnlocked(
		val userId: String,
	) : RuntimeResponse {
		override fun toString() = "AccountUnlocked"
	}

	@Serializable
	@SerialName("waitingVaultDismissed")
	data class WaitingVaultDismissed(
		val userId: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "WaitingVaultDismissed"
	}

	@Serializable
	@SerialName("keyWordsRead")
	data class KeyWordsRead(
		val words: KeyWords,
	) : RuntimeResponse {
		override fun toString() = "KeyWordsRead"
	}

	@Serializable
	@SerialName("teamMemberRoleUpdated")
	data class TeamMemberRoleUpdated(
		val role: TeamRole,
		val teamId: String,
		val userId: String,
	) : RuntimeResponse {
		override fun toString() = "TeamMemberRoleUpdated"
	}

	@Serializable
	@SerialName("teamLeft")
	data class TeamLeft(
		val teamId: String,
	) : RuntimeResponse {
		override fun toString() = "TeamLeft"
	}

	@Serializable
	@SerialName("memberRemoved")
	data class MemberRemoved(
		val membersChanged: Boolean,
		val vaultIdsDue: List<String>,
		val vaultsDueForOthers: Long,
	) : RuntimeResponse {
		override fun toString() = "MemberRemoved"
	}

	@Serializable
	@SerialName("vaultKeyReplaced")
	data class VaultKeyReplaced(
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultKeyReplaced"
	}

	@Serializable
	@SerialName("vaultKeyConfirmed")
	data class VaultKeyConfirmed(
		val accountId: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultKeyConfirmed"
	}

	@Serializable
	@SerialName("vaultMembersConfirmed")
	data class VaultMembersConfirmed(
		val accountId: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultMembersConfirmed"
	}

	@Serializable
	@SerialName("vaultKeyLeavesUnreadable")
	data class VaultKeyLeavesUnreadable(
		val count: Long,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultKeyLeavesUnreadable"
	}

	@Serializable
	@SerialName("myTeamInvitations")
	data class MyTeamInvitations(
		val invitations: List<MyTeamInvitation>,
	) : RuntimeResponse {
		override fun toString() = "MyTeamInvitations"
	}

	@Serializable
	@SerialName("myTeamInvitationAccepted")
	data class MyTeamInvitationAccepted(
		val teamId: String,
		val teamName: String,
	) : RuntimeResponse {
		override fun toString() = "MyTeamInvitationAccepted"
	}

	@Serializable
	@SerialName("myTeamInvitationAcceptRefreshRequired")
	data class MyTeamInvitationAcceptRefreshRequired(
		val teamId: String,
		val teamName: String,
	) : RuntimeResponse {
		override fun toString() = "MyTeamInvitationAcceptRefreshRequired"
	}

	@Serializable
	@SerialName("myTeamInvitationDeclined")
	data object MyTeamInvitationDeclined : RuntimeResponse

	@Serializable
	@SerialName("myTeamInvitationUncertain")
	data class MyTeamInvitationUncertain(
		val action: MyInvitationAction,
		val currentTeamId: String?,
		val invitationId: String,
		val pending: Boolean?,
	) : RuntimeResponse {
		override fun toString() = "MyTeamInvitationUncertain"
	}

	@Serializable
	@SerialName("teamInvitationCreated")
	data class TeamInvitationCreated(
		val invitationId: String,
		val link: String,
	) : RuntimeResponse {
		override fun toString() = "TeamInvitationCreated"
	}

	@Serializable
	@SerialName("teamInvitationVaultsSet")
	data class TeamInvitationVaultsSet(
		val invitationId: String,
	) : RuntimeResponse {
		override fun toString() = "TeamInvitationVaultsSet"
	}

	@Serializable
	@SerialName("teamInvitationUncertain")
	data object TeamInvitationUncertain : RuntimeResponse

	@Serializable
	@SerialName("teamInvitationCancelled")
	data class TeamInvitationCancelled(
		val invitationId: String,
	) : RuntimeResponse {
		override fun toString() = "TeamInvitationCancelled"
	}

	@Serializable
	@SerialName("teamInvitationResent")
	data class TeamInvitationResent(
		val invitationId: String,
		val link: String,
	) : RuntimeResponse {
		override fun toString() = "TeamInvitationResent"
	}

	@Serializable
	@SerialName("teamInvitationAdminUncertain")
	data class TeamInvitationAdminUncertain(
		val action: InvitationAdminAction,
		val invitationId: String,
		val pending: Boolean?,
	) : RuntimeResponse {
		override fun toString() = "TeamInvitationAdminUncertain"
	}

	@Serializable
	@SerialName("teamPage")
	data class TeamPage(
		val page: TeamPageData,
	) : RuntimeResponse {
		override fun toString() = "TeamPage"
	}

	@Serializable
	@SerialName("currentUser")
	data class CurrentUser(
		val user: CurrentUserData,
	) : RuntimeResponse {
		override fun toString() = "CurrentUser"
	}

	@Serializable
	@SerialName("nameChanged")
	data object NameChanged : RuntimeResponse

	@Serializable
	@SerialName("emergencyKitChecked")
	data class EmergencyKitChecked(
		val isRight: Boolean,
	) : RuntimeResponse {
		override fun toString() = "EmergencyKitChecked"
	}

	@Serializable
	@SerialName("passwordMade")
	data class PasswordMade(
		val made: NewPassword,
	) : RuntimeResponse {
		override fun toString() = "PasswordMade"
	}

	@Serializable
	@SerialName("passwordRated")
	data class PasswordRated(
		val strength: NewPasswordStrength,
	) : RuntimeResponse {
		override fun toString() = "PasswordRated"
	}

	@Serializable
	@SerialName("itemTotp")
	data class ItemTotp(
		val code: String,
	) : RuntimeResponse {
		override fun toString() = "ItemTotp"
	}

	@Serializable
	@SerialName("itemTotpKey")
	data class ItemTotpKey(
		val key: String,
	) : RuntimeResponse {
		override fun toString() = "ItemTotpKey"
	}

	@Serializable
	@SerialName("itemMovedToAccount")
	data class ItemMovedToAccount(
		val accountId: String,
		val itemId: String,
	) : RuntimeResponse {
		override fun toString() = "ItemMovedToAccount"
	}

	@Serializable
	@SerialName("emergencyKitWritten")
	data class EmergencyKitWritten(
		val text: String,
	) : RuntimeResponse {
		override fun toString() = "EmergencyKitWritten"
	}

	@Serializable
	@SerialName("serverCodeRead")
	data class ServerCodeRead(
		val address: String?,
	) : RuntimeResponse {
		override fun toString() = "ServerCodeRead"
	}

	@Serializable
	@SerialName("emergencyKitRead")
	data class EmergencyKitRead(
		val kit: EmergencyKit?,
	) : RuntimeResponse {
		override fun toString() = "EmergencyKitRead"
	}

	@Serializable
	@SerialName("serverRouteHost")
	data class ServerRouteHost(
		val host: String,
	) : RuntimeResponse {
		override fun toString() = "ServerRouteHost"
	}

	@Serializable
	@SerialName("serverRoutes")
	data class ServerRoutes(
		val origins: List<String>?,
	) : RuntimeResponse {
		override fun toString() = "ServerRoutes"
	}

	@Serializable
	@SerialName("deviceSessions")
	data class DeviceSessions(
		val sessions: List<DeviceSession>,
	) : RuntimeResponse {
		override fun toString() = "DeviceSessions"
	}

	@Serializable
	@SerialName("deviceSessionRenamed")
	data class DeviceSessionRenamed(
		val deviceName: String,
		val sessionId: String,
	) : RuntimeResponse {
		override fun toString() = "DeviceSessionRenamed"
	}

	@Serializable
	@SerialName("deviceSessionRevoked")
	data class DeviceSessionRevoked(
		val sessionId: String,
	) : RuntimeResponse {
		override fun toString() = "DeviceSessionRevoked"
	}

	@Serializable
	@SerialName("currentDeviceSessionRevokeRefused")
	data class CurrentDeviceSessionRevokeRefused(
		val sessionId: String,
	) : RuntimeResponse {
		override fun toString() = "CurrentDeviceSessionRevokeRefused"
	}

	@Serializable
	@SerialName("teamMemberAccess")
	data class TeamMemberAccessAnswer(
		val access: TeamMemberAccess,
	) : RuntimeResponse {
		override fun toString() = "TeamMemberAccessAnswer"
	}

	@Serializable
	@SerialName("teamUpdated")
	data class TeamUpdated(
		val teamId: String,
	) : RuntimeResponse {
		override fun toString() = "TeamUpdated"
	}

	@Serializable
	@SerialName("vaultChanged")
	data class VaultChanged(
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultChanged"
	}

	@Serializable
	@SerialName("vaultMemberRoleUpdated")
	data class VaultMemberRoleUpdated(
		val role: VaultRole,
		val userId: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultMemberRoleUpdated"
	}

	@Serializable
	@SerialName("travelMode")
	data class TravelMode(
		val accountId: String,
		val result: TravelModeCommandResult,
	) : RuntimeResponse {
		override fun toString() = "TravelMode"
	}

	@Serializable
	@SerialName("activityRecorded")
	data object ActivityRecorded : RuntimeResponse

	@Serializable
	@SerialName("appLeft")
	data class AppLeft(
		val locksInMs: Long? = null,
	) : RuntimeResponse {
		override fun toString() = "AppLeft"
	}

	@Serializable
	@SerialName("networkReturnNoted")
	data object NetworkReturnNoted : RuntimeResponse

	@Serializable
	@SerialName("languageSet")
	data object LanguageSet : RuntimeResponse

	@Serializable
	@SerialName("deviceRechecked")
	data class DeviceRechecked(
		val restartRequired: Boolean,
	) : RuntimeResponse {
		override fun toString() = "DeviceRechecked"
	}

	@Serializable
	@SerialName("localSecuritySettings")
	data class LocalSecuritySettings(
		val accountId: String,
		val inactivityTimeoutMs: String,
		val masterPasswordReentryPeriodMs: String,
	) : RuntimeResponse {
		override fun toString() = "LocalSecuritySettings"
	}

	@Serializable
	@SerialName("accountsUnlocked")
	data class AccountsUnlocked(
		val accounts: List<AccountUnlockResult>,
	) : RuntimeResponse {
		override fun toString() = "AccountsUnlocked"
	}

	@Serializable
	@SerialName("biometricAvailability")
	data class BiometricAvailability(
		val accounts: List<BiometricAccountAvailability>,
		val hardware: BiometricHardware,
		val masterPasswordReentryPeriodMs: String,
	) : RuntimeResponse {
		override fun toString() = "BiometricAvailability"
	}

	@Serializable
	@SerialName("biometricEnabled")
	data class BiometricEnabled(
		val accountId: String,
		val enabled: Boolean,
	) : RuntimeResponse {
		override fun toString() = "BiometricEnabled"
	}

	@Serializable
	@SerialName("biometricUnlock")
	data class BiometricUnlock(
		val accounts: List<BiometricAccountUnlock>,
	) : RuntimeResponse {
		override fun toString() = "BiometricUnlock"
	}

	@Serializable
	@SerialName("masterPasswordReentryPeriod")
	data class MasterPasswordReentryPeriod(
		val periodMs: String,
	) : RuntimeResponse {
		override fun toString() = "MasterPasswordReentryPeriod"
	}

	@Serializable
	@SerialName("localData")
	data class LocalData(
		val accounts: List<LocalDataAccount>,
	) : RuntimeResponse {
		override fun toString() = "LocalData"
	}

	@Serializable
	@SerialName("localDataReset")
	data object LocalDataReset : RuntimeResponse

	@Serializable
	@SerialName("versionChosen")
	data class VersionChosen(
		val itemId: String,
	) : RuntimeResponse {
		override fun toString() = "VersionChosen"
	}

	@Serializable
	@SerialName("unsavedChangeDismissed")
	data class UnsavedChangeDismissed(
		val accountId: String,
		val operationId: String,
	) : RuntimeResponse {
		override fun toString() = "UnsavedChangeDismissed"
	}

	@Serializable
	@SerialName("newerItemsSaved")
	data class NewerItemsSaved(
		val left: Long,
		val saved: Long,
	) : RuntimeResponse {
		override fun toString() = "NewerItemsSaved"
	}

	@Serializable
	@SerialName("serverSearched")
	data class ServerSearched(
		val answer: ServerSearch,
	) : RuntimeResponse {
		override fun toString() = "ServerSearched"
	}

	@Serializable
	@SerialName("secretKeyHintRead")
	data class SecretKeyHintRead(
		val hint: String?,
	) : RuntimeResponse {
		override fun toString() = "SecretKeyHintRead"
	}

	@Serializable
	@SerialName("signedIn")
	data class SignedIn(
		val accountId: String,
		val userId: String,
	) : RuntimeResponse {
		override fun toString() = "SignedIn"
	}

	@Serializable
	@SerialName("recoveryBegun")
	data class RecoveryBegun(
		val codeRequired: Boolean,
	) : RuntimeResponse {
		override fun toString() = "RecoveryBegun"
	}

	@Serializable
	@SerialName("recoveryCodeChecked")
	data class RecoveryCodeChecked(
		val accepted: Boolean,
	) : RuntimeResponse {
		override fun toString() = "RecoveryCodeChecked"
	}

	@Serializable
	@SerialName("recoveryKeyRejected")
	data object RecoveryKeyRejected : RuntimeResponse

	@Serializable
	@SerialName("recoveryPrepared")
	data class RecoveryPrepared(
		val kit: EmergencyKit,
	) : RuntimeResponse {
		override fun toString() = "RecoveryPrepared"
	}

	@Serializable
	@SerialName("accountRecovered")
	data class AccountRecovered(
		val accountId: String?,
	) : RuntimeResponse {
		override fun toString() = "AccountRecovered"
	}

	@Serializable
	@SerialName("accountSetupDiscarded")
	data object AccountSetupDiscarded : RuntimeResponse

	@Serializable
	@SerialName("accountKeyPrepared")
	data class AccountKeyPrepared(
		val key: String,
		val kit: EmergencyKit,
	) : RuntimeResponse {
		override fun toString() = "AccountKeyPrepared"
	}

	@Serializable
	@SerialName("emailChangePrepared")
	data class EmailChangePrepared(
		val codeRequired: Boolean,
	) : RuntimeResponse {
		override fun toString() = "EmailChangePrepared"
	}

	@Serializable
	@SerialName("credentialsChanged")
	data class CredentialsChanged(
		val unlocked: Boolean,
	) : RuntimeResponse {
		override fun toString() = "CredentialsChanged"
	}

	@Serializable
	@SerialName("accessChanged")
	data class AccessChanged(
		val access: AccountAccessState,
		val accountId: String,
	) : RuntimeResponse {
		override fun toString() = "AccessChanged"
	}

	@Serializable
	@SerialName("accountDeletion")
	data class AccountDeletion(
		val outcome: AccountDeletionOutcome,
	) : RuntimeResponse {
		override fun toString() = "AccountDeletion"
	}

	@Serializable
	@SerialName("vaultDeletionAccepted")
	data class VaultDeletionAccepted(
		val operationId: String,
		val replicaRevision: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultDeletionAccepted"
	}

	@Serializable
	@SerialName("vaultUpdateAccepted")
	data class VaultUpdateAccepted(
		val operationId: String,
		val replicaRevision: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultUpdateAccepted"
	}

	@Serializable
	@SerialName("vaultCreationAccepted")
	data class VaultCreationAccepted(
		val operationId: String,
		val replicaRevision: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "VaultCreationAccepted"
	}

	@Serializable
	@SerialName("accepted")
	data class Accepted(
		val itemId: String,
		val operationId: String,
		val replicaRevision: String,
	) : RuntimeResponse {
		override fun toString() = "Accepted"
	}

	@Serializable
	@SerialName("itemEditNotSaved")
	data class ItemEditNotSaved(
		val operationId: String,
		val rejectionCode: String,
	) : RuntimeResponse {
		override fun toString() = "ItemEditNotSaved"
	}

	@Serializable
	@SerialName("itemDraftRefused")
	data class ItemDraftRefused(
		val field: ItemDraftField,
	) : RuntimeResponse {
		override fun toString() = "ItemDraftRefused"
	}

	@Serializable
	@SerialName("itemDraftFits")
	data object ItemDraftFits : RuntimeResponse

	@Serializable
	@SerialName("importBatchAccepted")
	data class ImportBatchAccepted(
		val itemIds: List<String>,
		val operationId: String,
		val replicaRevision: String,
		val vaultId: String,
	) : RuntimeResponse {
		override fun toString() = "ImportBatchAccepted"
	}

	@Serializable
	@SerialName("shareLinkCreated")
	data class ShareLinkCreated(
		val accountId: String,
		val itemId: String,
		val link: CreatedShareLink,
	) : RuntimeResponse {
		override fun toString() = "ShareLinkCreated"
	}

	@Serializable
	@SerialName("shareLinkRefused")
	data class ShareLinkRefused(
		val reason: ShareRefusal,
	) : RuntimeResponse {
		override fun toString() = "ShareLinkRefused"
	}

	@Serializable
	@SerialName("itemShareLinks")
	data class ItemShareLinks(
		val accountId: String,
		val baseShareUrl: String,
		val itemId: String,
		val links: List<ShareLinkSummary>,
	) : RuntimeResponse {
		override fun toString() = "ItemShareLinks"
	}

	@Serializable
	@SerialName("noted")
	data object Noted : RuntimeResponse

	@Serializable
	@SerialName("madePasswords")
	data class MadePasswords(
		val passwords: List<MadePassword>,
	) : RuntimeResponse {
		override fun toString() = "MadePasswords"
	}

	@Serializable
	@SerialName("filledIn")
	data class FilledIn(
		val hasMore: Boolean,
		val values: List<FilledValue>,
	) : RuntimeResponse {
		override fun toString() = "FilledIn"
	}

	@Serializable
	@SerialName("itemsFound")
	data class ItemsFound(
		val found: ItemSearchResult,
	) : RuntimeResponse {
		override fun toString() = "ItemsFound"
	}

	@Serializable
	@SerialName("itemValueRead")
	data class ItemValueRead(
		val value: String,
	) : RuntimeResponse {
		override fun toString() = "ItemValueRead"
	}

	@Serializable
	@SerialName("itemValuesSuggested")
	data class ItemValuesSuggested(
		val suggestions: ItemSuggestions,
	) : RuntimeResponse {
		override fun toString() = "ItemValuesSuggested"
	}

	@Serializable
	@SerialName("vaultIconSuggested")
	data class VaultIconSuggested(
		val icon: String,
	) : RuntimeResponse {
		override fun toString() = "VaultIconSuggested"
	}

	@Serializable
	@SerialName("passwordsSeenCounted")
	data class PasswordsSeenCounted(
		val count: Long,
	) : RuntimeResponse {
		override fun toString() = "PasswordsSeenCounted"
	}

	@Serializable
	@SerialName("draftRead")
	data class DraftRead(
		val draft: FormDraft?,
	) : RuntimeResponse {
		override fun toString() = "DraftRead"
	}

	@Serializable
	@SerialName("vaultItemsCounted")
	data class VaultItemsCounted(
		val items: Long,
		val trashed: Long,
	) : RuntimeResponse {
		override fun toString() = "VaultItemsCounted"
	}

	@Serializable
	@SerialName("twinsCounted")
	data class TwinsCounted(
		val count: Long,
	) : RuntimeResponse {
		override fun toString() = "TwinsCounted"
	}

	@Serializable
	@SerialName("totpLinkRead")
	data class TotpLinkRead(
		val setup: TotpSetup?,
	) : RuntimeResponse {
		override fun toString() = "TotpLinkRead"
	}

	@Serializable
	@SerialName("loginsFound")
	data class LoginsFound(
		val logins: LoginsForPage,
	) : RuntimeResponse {
		override fun toString() = "LoginsFound"
	}

	@Serializable
	@SerialName("whatToSave")
	data class WhatToSaveAnswer(
		val answer: WhatToSave,
	) : RuntimeResponse {
		override fun toString() = "WhatToSaveAnswer"
	}

	@Serializable
	@SerialName("passkeyChoices")
	data class PasskeyChoices(
		val choices: List<PasskeyChoice>,
	) : RuntimeResponse {
		override fun toString() = "PasskeyChoices"
	}

	@Serializable
	@SerialName("personRequired")
	data object PersonRequired : RuntimeResponse

	@Serializable
	@SerialName("passkeyUsed")
	data class PasskeyUsed(
		val assertion: PasskeyAssertion,
	) : RuntimeResponse {
		override fun toString() = "PasskeyUsed"
	}

	@Serializable
	@SerialName("passkeyCreated")
	data class PasskeyCreated(
		val created: CreatedPasskey,
	) : RuntimeResponse {
		override fun toString() = "PasskeyCreated"
	}

	@Serializable
	@SerialName("passkeyExists")
	data object PasskeyExists : RuntimeResponse

	@Serializable
	@SerialName("ownShareLinks")
	data class OwnShareLinks(
		val links: List<OwnShareLink>,
	) : RuntimeResponse {
		override fun toString() = "OwnShareLinks"
	}

	@Serializable
	@SerialName("shareAccessLogs")
	data class ShareAccessLogs(
		val accountId: String,
		val linkId: String,
		val logs: List<ShareAccessLog>,
	) : RuntimeResponse {
		override fun toString() = "ShareAccessLogs"
	}

	@Serializable
	@SerialName("shareLinkRevoked")
	data class ShareLinkRevoked(
		val accountId: String,
		val linkId: String,
	) : RuntimeResponse {
		override fun toString() = "ShareLinkRevoked"
	}

	@Serializable
	@SerialName("attachmentRenamed")
	data class AttachmentRenamed(
		val accountId: String,
		val attachmentId: String,
	) : RuntimeResponse {
		override fun toString() = "AttachmentRenamed"
	}

	@Serializable
	@SerialName("attachmentDeleted")
	data class AttachmentDeleted(
		val accountId: String,
		val attachmentId: String,
	) : RuntimeResponse {
		override fun toString() = "AttachmentDeleted"
	}

	@Serializable
	@SerialName("attachmentDownloaded")
	data class AttachmentDownloaded(
		val accountId: String,
		val attachmentId: String,
	) : RuntimeResponse {
		override fun toString() = "AttachmentDownloaded"
	}

	@Serializable
	@SerialName("attachmentUploaded")
	data class AttachmentUploaded(
		val attachmentId: String,
		val replicaRevision: String,
	) : RuntimeResponse {
		override fun toString() = "AttachmentUploaded"
	}

	@Serializable
	@SerialName("teardown")
	data class Teardown(
		val failures: List<TeardownPhase> = emptyList(),
		val scope: TeardownScope,
		val status: TeardownStatus,
	) : RuntimeResponse {
		override fun toString() = "Teardown"
	}
}

@Serializable
data class RuntimeStatusProjection(
	val accountId: String?,
	val accounts: List<AccountStatus>,
	val closed: Boolean,
	val pendingLocalChanges: Long? = null,
	val revision: String,
) {
	override fun toString() = "RuntimeStatusProjection"
}

@Serializable
data class SecureNoteItemData(
	val customFields: List<CustomField> = emptyList(),
	val note: String,
	val notes: String? = null,
	val tags: List<String> = emptyList(),
	val title: String,
) {
	override fun toString() = "SecureNoteItemData"
}

@Serializable
data class SeenPassword(
	val itemId: String,
	val sameAs: String? = null,
) {
	override fun toString() = "SeenPassword"
}

@Serializable
sealed interface ServerSearch {
	@Serializable
	@SerialName("found")
	data class Found(
		val sendsMail: Boolean,
		val serverUrl: String,
	) : ServerSearch {
		override fun toString() = "Found"
	}

	@Serializable
	@SerialName("closed")
	data class Closed(
		val hasSecret: Boolean,
	) : ServerSearch {
		override fun toString() = "Closed"
	}

	@Serializable
	@SerialName("notEncrypted")
	data object NotEncrypted : ServerSearch

	@Serializable
	@SerialName("keyChanged")
	data object KeyChanged : ServerSearch

	@Serializable
	@SerialName("noBittery")
	data object NoBittery : ServerSearch

	@Serializable
	@SerialName("silent")
	data object Silent : ServerSearch
}

@Serializable
data class ShareAccessLog(
	val accessedAt: String,
	val accessedByEmail: String?,
	val id: String,
	val success: Boolean,
	val tries: Int,
) {
	override fun toString() = "ShareAccessLog"
}

@Serializable
enum class ShareExpiration {
	@SerialName("1hour")
	_1hour,
	@SerialName("1day")
	_1day,
	@SerialName("7days")
	_7days,
	@SerialName("14days")
	_14days,
	@SerialName("30days")
	_30days,
}

@Serializable
enum class ShareLinkAccessMode {
	@SerialName("anyone")
	Anyone,
	@SerialName("email-restricted")
	EmailRestricted,
}

@Serializable
enum class ShareLinkStatus {
	@SerialName("active")
	Active,
	@SerialName("expired")
	Expired,
	@SerialName("exhausted")
	Exhausted,
	@SerialName("revoked")
	Revoked,
}

@Serializable
data class ShareLinkSummary(
	val accessCount: Int,
	val accessMode: ShareLinkAccessMode,
	val allowedEmail: String?,
	val createdAt: String,
	val expiresAt: String,
	val id: String,
	val isOneTimeUse: Boolean,
	val status: ShareLinkStatus,
) {
	override fun toString() = "ShareLinkSummary"
}

@Serializable
enum class ShareRefusal {
	@SerialName("itemMissing")
	ItemMissing,
	@SerialName("readOnly")
	ReadOnly,
	@SerialName("nothingToShare")
	NothingToShare,
}

@Serializable
data class SharedItemName(
	val title: String,
	val vaultId: String,
	val vaultName: String,
) {
	override fun toString() = "SharedItemName"
}

@Serializable
data class SimilarLogin(
	val isSuspicious: Boolean,
	val login: LoginForPage,
) {
	override fun toString() = "SimilarLogin"
}

@Serializable
data class TagLook(
	val color: Long,
	val name: String,
) {
	override fun toString() = "TagLook"
}

@Serializable
data class TeamMemberAccess(
	val devices: List<TeamMemberDevice>,
	val shareLinks: List<TeamMemberShareLink>,
	val userId: String,
	val vaults: List<TeamMemberVaultAccess>,
) {
	override fun toString() = "TeamMemberAccess"
}

@Serializable
data class TeamMemberDevice(
	val browserName: String?,
	val deviceName: String?,
	val id: String,
	val lastActiveAt: String,
	val osName: String?,
) {
	override fun toString() = "TeamMemberDevice"
}

@Serializable
data class TeamMemberShareLink(
	val accessCount: Long,
	val allowedEmail: String?,
	val expiresAt: String,
	val id: String,
	val isExpired: Boolean,
	val status: ShareLinkStatus,
) {
	override fun toString() = "TeamMemberShareLink"
}

@Serializable
data class TeamMemberVaultAccess(
	val id: String,
	val itemCount: Long,
	val name: String,
	val role: VaultRole,
) {
	override fun toString() = "TeamMemberVaultAccess"
}

@Serializable
data class TeamPageData(
	val invitations: List<TeamPageInvitation>,
	val lockedAccounts: List<TeamPageLockedAccount>,
	val members: List<TeamPageMember>,
	val team: TeamPageDetails?,
	val user: TeamPageUser,
) {
	override fun toString() = "TeamPageData"
}

@Serializable
data class TeamPageDetails(
	val createdAt: String,
	val id: String,
	val imageUrl: String?,
	val invitedBy: String?,
	val name: String,
	val updatedAt: String,
	val userRole: TeamRole,
	val waitingVaultCount: Long,
) {
	override fun toString() = "TeamPageDetails"
}

@Serializable
data class TeamPageInvitation(
	val createdAt: String,
	val email: String,
	val expiresAt: String,
	val id: String,
	val invitedBy: String,
	val role: TeamRole,
	val status: InvitationStatus,
	val vaults: List<NamedVaultAccess>,
) {
	override fun toString() = "TeamPageInvitation"
}

@Serializable
data class TeamPageLockedAccount(
	val email: String,
	val lockedAt: String,
	val lockedBy: String,
	val name: String,
	val userId: String,
) {
	override fun toString() = "TeamPageLockedAccount"
}

@Serializable
data class TeamPageMember(
	val canBeLocked: Boolean,
	val email: String,
	val joinedAt: String,
	val name: String,
	val role: TeamRole,
	val userId: String,
	val waitingVaults: List<NamedVaultAccess>,
) {
	override fun toString() = "TeamPageMember"
}

@Serializable
data class TeamPageProblem(
	val code: ErrorCode,
	val limitMegabytes: Long? = null,
	val message: String,
	val requestId: String,
	val retryAfterSeconds: Long?,
	val retryable: Boolean,
	val status: Long,
) {
	override fun toString() = "TeamPageProblem"
}

@Serializable
data class TeamPageUser(
	val email: String,
	val id: String,
	val name: String,
) {
	override fun toString() = "TeamPageUser"
}

@Serializable
enum class TeamRole {
	@SerialName("owner")
	Owner,
	@SerialName("admin")
	Admin,
	@SerialName("member")
	Member,
}

@Serializable
enum class TeardownPhase {
	@SerialName("platformStorage")
	PlatformStorage,
	@SerialName("replica")
	Replica,
}

@Serializable
sealed interface TeardownScope {
	@Serializable
	@SerialName("account")
	data class Account(
		val accountId: String,
	) : TeardownScope {
		override fun toString() = "Account"
	}

	@Serializable
	@SerialName("device")
	data object Device : TeardownScope
}

@Serializable
enum class TeardownStatus {
	@SerialName("complete")
	Complete,
	@SerialName("incomplete")
	Incomplete,
}

@Serializable
enum class TotpAlgorithm {
	@SerialName("SHA1")
	Sha1,
	@SerialName("SHA256")
	Sha256,
	@SerialName("SHA512")
	Sha512,
}

@Serializable
data class TotpSetup(
	val accountName: String? = null,
	val algorithm: TotpAlgorithm,
	val digits: Int,
	val issuer: String? = null,
	val period: Long,
	val secret: String,
) {
	override fun toString() = "TotpSetup"
}

@Serializable
sealed interface TravelModeCommandResult {
	@Serializable
	@SerialName("confirmed")
	data object Confirmed : TravelModeCommandResult

	@Serializable
	@SerialName("retryRequired")
	data object RetryRequired : TravelModeCommandResult

	@Serializable
	@SerialName("uncertain")
	data object Uncertain : TravelModeCommandResult
}

@Serializable
data class TravelModeProjection(
	val accountId: String,
	val isOn: Boolean,
	val revision: String,
) {
	override fun toString() = "TravelModeProjection"
}

@Serializable
data class TypedLogin(
	val address: String,
	val password: String,
	val userName: String,
) {
	override fun toString() = "TypedLogin"
}

@Serializable
enum class UnconfirmedKeyReason {
	@SerialName("replaced")
	Replaced,
	@SerialName("notMadeByYou")
	NotMadeByYou,
}

@Serializable
data class UnsavedChange(
	val acceptedAt: String,
	val hasContent: Boolean,
	val isQuestion: Boolean,
	val items: List<UnsavedItem>,
	val kind: OperationProjectionKind,
	val operationId: String,
	val rejectionCode: String,
	val vaultId: String,
) {
	override fun toString() = "UnsavedChange"
}

@Serializable
data class UnsavedItem(
	val itemId: String,
	val title: String?,
) {
	override fun toString() = "UnsavedItem"
}

@Serializable
data class UnsavedMark(
	val itemCount: Long,
	val operationId: String,
	val rejectionCode: String,
) {
	override fun toString() = "UnsavedMark"
}

@Serializable
data class VaultAccess(
	val role: VaultRole,
	val vaultId: String,
) {
	override fun toString() = "VaultAccess"
}

@Serializable
enum class VaultColor {
	@SerialName("teal")
	Teal,
	@SerialName("blue")
	Blue,
	@SerialName("green")
	Green,
	@SerialName("ochre")
	Ochre,
	@SerialName("orange")
	Orange,
	@SerialName("red")
	Red,
	@SerialName("pink")
	Pink,
	@SerialName("gray")
	Gray,
}

@Serializable
data class VaultHit(
	val isNamed: Boolean,
	val itemCount: Long,
	val vaultId: String,
) {
	override fun toString() = "VaultHit"
}

@Serializable
data class VaultMemberProjection(
	val email: String,
	val isUnconfirmed: Boolean = false,
	val isYou: Boolean,
	val name: String,
	val role: VaultRole,
	val userId: String,
) {
	override fun toString() = "VaultMemberProjection"
}

@Serializable
data class VaultProjection(
	val color: VaultColor,
	val icon: String? = null,
	val imageUrl: String? = null,
	val isWaiting: Boolean = false,
	val keyRotationDue: Boolean,
	val members: List<VaultMemberProjection>,
	val name: String,
	val role: VaultRole,
	val shortForm: String? = null,
	val unconfirmedKeyId: String? = null,
	val unconfirmedKeyReason: UnconfirmedKeyReason? = null,
	val vaultId: String,
	val vaultType: VaultProjectionType,
) {
	override fun toString() = "VaultProjection"
}

@Serializable
enum class VaultProjectionType {
	@SerialName("personal")
	Personal,
	@SerialName("team")
	Team,
}

@Serializable
enum class VaultRole {
	@SerialName("owner")
	Owner,
	@SerialName("admin")
	Admin,
	@SerialName("member")
	Member,
	@SerialName("read-only")
	ReadOnly,
}

@Serializable
sealed interface VaultTextPatch {
	@Serializable
	@SerialName("unchanged")
	data object Unchanged : VaultTextPatch

	@Serializable
	@SerialName("clear")
	data object Clear : VaultTextPatch

	@Serializable
	@SerialName("set")
	data class Set(
		val value: String,
	) : VaultTextPatch {
		override fun toString() = "Set"
	}
}

@Serializable
enum class VersionToKeep {
	@SerialName("own")
	Own,
	@SerialName("theirs")
	Theirs,
}

@Serializable
sealed interface WhatToSave {
	@Serializable
	@SerialName("nothing")
	data object Nothing : WhatToSave

	@Serializable
	@SerialName("elsewhere")
	data object Elsewhere : WhatToSave

	@Serializable
	@SerialName("locked")
	data object Locked : WhatToSave

	@Serializable
	@SerialName("new")
	data class New(
		val accountId: String,
		val vaultId: String,
	) : WhatToSave {
		override fun toString() = "New"
	}

	@Serializable
	@SerialName("changed")
	data class Changed(
		val logins: List<LoginForPage>,
	) : WhatToSave {
		override fun toString() = "Changed"
	}
}

@Serializable
enum class WordLanguage {
	@SerialName("en")
	En,
	@SerialName("de")
	De,
}

@Serializable
data class WritableVaultCatalogProjection(
	val revision: String,
	val vaults: List<WritableVaultProjection>,
) {
	override fun toString() = "WritableVaultCatalogProjection"
}

@Serializable
data class WritableVaultProjection(
	val accountId: String,
	val color: VaultColor,
	val icon: String? = null,
	val imageUrl: String? = null,
	val members: List<VaultMemberProjection>,
	val name: String,
	val role: VaultRole,
	val shortForm: String? = null,
	val vaultId: String,
	val vaultType: VaultProjectionType,
) {
	override fun toString() = "WritableVaultProjection"
}

@OptIn(ExperimentalSerializationApi::class)
@JsonClassDiscriminator("line")
@Serializable
sealed interface WrittenLine {
	@Serializable
	@SerialName("loginTitle")
	data class LoginTitle(
		val text: String,
	) : WrittenLine {
		override fun toString() = "LoginTitle"
	}

	@Serializable
	@SerialName("website")
	data class Website(
		val text: String,
	) : WrittenLine {
		override fun toString() = "Website"
	}

	@Serializable
	@SerialName("cardNumber")
	data class CardNumber(
		val text: String,
	) : WrittenLine {
		override fun toString() = "CardNumber"
	}

	@Serializable
	@SerialName("identityTitle")
	data class IdentityTitle(
		val text: String,
	) : WrittenLine {
		override fun toString() = "IdentityTitle"
	}

	@Serializable
	@SerialName("personName")
	data class PersonName(
		val firstName: String,
		val lastName: String,
	) : WrittenLine {
		override fun toString() = "PersonName"
	}
}
