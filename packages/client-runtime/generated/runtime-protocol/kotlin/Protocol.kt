// This file is generated. Do not edit.
package com.bittery.mobile.core.protocol

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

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
data class AccountDisplayIdentity(
	val email: String,
	val name: String,
	val secretKeyHint: String,
	val serverUrl: String,
	val teamAvatarUrl: String?,
	val teamName: String?,
) {
	override fun toString() = "AccountDisplayIdentity"
}

@Serializable
data class AccountStatus(
	val access: AccountAccessState,
	val accountId: String,
	val displayIdentity: AccountDisplayIdentity? = null,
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
enum class AccountWaitingReason {
	@SerialName("reauthenticationRequired")
	ReauthenticationRequired,
	@SerialName("deviceSignedOut")
	DeviceSignedOut,
	@SerialName("removedFromTeam")
	RemovedFromTeam,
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
	@SerialName("CONFLICT")
	Conflict,
	@SerialName("RATE_LIMITED")
	RateLimited,
	@SerialName("PAYLOAD_TOO_LARGE")
	PayloadTooLarge,
	@SerialName("INVALID_REQUEST")
	InvalidRequest,
	@SerialName("UNSUPPORTED_MEDIA_TYPE")
	UnsupportedMediaType,
	@SerialName("PRECONDITION_REQUIRED")
	PreconditionRequired,
	@SerialName("VERSION_CONFLICT")
	VersionConflict,
	@SerialName("API_ROUTE_NOT_FOUND")
	ApiRouteNotFound,
	@SerialName("METHOD_NOT_ALLOWED")
	MethodNotAllowed,
	@SerialName("SERVICE_UNAVAILABLE")
	ServiceUnavailable,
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
	@SerialName("INVALID_ITEM_STATE")
	InvalidItemState,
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
sealed interface ObservationRequest {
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
	@SerialName("ACCOUNT_ALREADY_INSTALLED")
	AccountAlreadyInstalled,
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
	@SerialName("QUOTA_EXCEEDED")
	QuotaExceeded,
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
	@SerialName("VAULT_KEY_SUPERSEDED")
	VaultKeySuperseded,
	@SerialName("VAULT_MEMBERS_CHANGED")
	VaultMembersChanged,
	@SerialName("VAULT_KEY_UNCONFIRMED")
	VaultKeyUnconfirmed,
	@SerialName("TRAVEL_MODE_ON")
	TravelModeOn,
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
	@SerialName("inspectLocalData")
	data object InspectLocalData : RuntimeRequest

	@Serializable
	@SerialName("resetLocalData")
	data object ResetLocalData : RuntimeRequest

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
	@SerialName("biometricUnlock")
	data class BiometricUnlock(
		val accountId: String,
		val promptMessage: String,
	) : RuntimeRequest {
		override fun toString() = "BiometricUnlock"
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
	@SerialName("signOut")
	data class SignOut(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "SignOut"
	}

	@Serializable
	@SerialName("removeAccount")
	data class RemoveAccount(
		val accountId: String,
	) : RuntimeRequest {
		override fun toString() = "RemoveAccount"
	}
}

@Serializable
sealed interface RuntimeResponse {
	@Serializable
	@SerialName("biometricUnlock")
	data class BiometricUnlock(
		val accounts: List<BiometricAccountUnlock>,
	) : RuntimeResponse {
		override fun toString() = "BiometricUnlock"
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
	@SerialName("signedIn")
	data class SignedIn(
		val accountId: String,
		val userId: String,
	) : RuntimeResponse {
		override fun toString() = "SignedIn"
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
	val revision: String,
) {
	override fun toString() = "RuntimeStatusProjection"
}

@Serializable
data class TeamPageFieldError(
	val code: String,
	val pointer: String,
) {
	override fun toString() = "TeamPageFieldError"
}

@Serializable
data class TeamPageProblem(
	val code: ErrorCode,
	val fieldErrors: List<TeamPageFieldError>,
	val message: String,
	val requestId: String,
	val retryAfterSeconds: Long?,
	val retryable: Boolean,
	val status: Long,
) {
	override fun toString() = "TeamPageProblem"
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
