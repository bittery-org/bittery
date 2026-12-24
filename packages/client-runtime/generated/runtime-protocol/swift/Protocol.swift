// This file is generated. Do not edit.

/// Nothing that is printed or dumped shows a value, so none reaches a log or a crash message.
protocol Unprinted: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {}

extension Unprinted {
	var description: String { "\(Self.self)" }
	var debugDescription: String { description }
	var customMirror: Mirror { Mirror(self, children: [:]) }
}

enum AccountAccessState: String, Decodable, Hashable, Sendable {
	case signedOut
	case locked
	case unlocked
}

struct AccountDisplayIdentity: Decodable, Hashable, Sendable, Unprinted {
	var email: String
	var name: String
	var secretKeyHint: String
	var serverUrl: String
	var teamAvatarUrl: String?
	var teamName: String?
}

struct AccountStatus: Decodable, Hashable, Sendable, Unprinted {
	var access: AccountAccessState
	var accountId: String
	var displayIdentity: AccountDisplayIdentity? = nil
	var lostChanges: Int = 0
	var offline: OfflineStatus? = nil
	var replicaRevision: String
	var unsavedChanges: Int = 0
	var unsentChanges: Int = 0
	var waitingReason: AccountWaitingReason? = nil
}

extension AccountStatus {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		access = try fields.decode(AccountAccessState.self, forKey: .access)
		accountId = try fields.decode(String.self, forKey: .accountId)
		displayIdentity = try fields.decodeIfPresent(AccountDisplayIdentity.self, forKey: .displayIdentity)
		lostChanges = try fields.decodeIfPresent(Int.self, forKey: .lostChanges) ?? 0
		offline = try fields.decodeIfPresent(OfflineStatus.self, forKey: .offline)
		replicaRevision = try fields.decode(String.self, forKey: .replicaRevision)
		unsavedChanges = try fields.decodeIfPresent(Int.self, forKey: .unsavedChanges) ?? 0
		unsentChanges = try fields.decodeIfPresent(Int.self, forKey: .unsentChanges) ?? 0
		waitingReason = try fields.decodeIfPresent(AccountWaitingReason.self, forKey: .waitingReason)
	}

	private enum CodingKeys: String, CodingKey {
		case access, accountId, displayIdentity, lostChanges, offline, replicaRevision, unsavedChanges, unsentChanges, waitingReason
	}
}

enum AccountWaitingReason: String, Decodable, Hashable, Sendable {
	case reauthenticationRequired
	case deviceSignedOut
	case removedFromTeam
}

struct BiometricAccountUnlock: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var failure: BiometricFailure?
}

enum BiometricFailure: String, Decodable, Hashable, Sendable {
	case unavailable
	case notEnrolled
	case notEnabled
	case passwordRequired
	case cancelled
	case failed
	case lockedOut
	case accountChanged
	case travelUnverified
	case storageUnavailable
	case enrollmentChanged
}

enum ErrorCode: String, Decodable, Hashable, Sendable {
	case internalError = "INTERNAL_ERROR"
	case badRequest = "BAD_REQUEST"
	case notFound = "NOT_FOUND"
	case forbidden = "FORBIDDEN"
	case unauthorized = "UNAUTHORIZED"
	case deviceSignedOut = "DEVICE_SIGNED_OUT"
	case removedFromTeam = "REMOVED_FROM_TEAM"
	case conflict = "CONFLICT"
	case rateLimited = "RATE_LIMITED"
	case payloadTooLarge = "PAYLOAD_TOO_LARGE"
	case invalidRequest = "INVALID_REQUEST"
	case unsupportedMediaType = "UNSUPPORTED_MEDIA_TYPE"
	case preconditionRequired = "PRECONDITION_REQUIRED"
	case versionConflict = "VERSION_CONFLICT"
	case apiRouteNotFound = "API_ROUTE_NOT_FOUND"
	case methodNotAllowed = "METHOD_NOT_ALLOWED"
	case serviceUnavailable = "SERVICE_UNAVAILABLE"
	case invalidQuery = "INVALID_QUERY"
	case invalidPageLimit = "INVALID_PAGE_LIMIT"
	case invalidLimit = "INVALID_LIMIT"
	case invalidCursor = "INVALID_CURSOR"
	case invalidIfMatch = "INVALID_IF_MATCH"
	case invalidVersion = "INVALID_VERSION"
	case invalidItemState = "INVALID_ITEM_STATE"
	case invalidEmail = "INVALID_EMAIL"
	case accountDeletionConfirmationMismatch = "ACCOUNT_DELETION_CONFIRMATION_MISMATCH"
	case accountDeletionBlocked = "ACCOUNT_DELETION_BLOCKED"
	case fieldCannotBeCleared = "FIELD_CANNOT_BE_CLEARED"
	case searchTooLong = "SEARCH_TOO_LONG"
	case invalidIdempotencyKey = "INVALID_IDEMPOTENCY_KEY"
	case idempotencyNotAllowed = "IDEMPOTENCY_NOT_ALLOWED"
	case invalidOperationId = "INVALID_OPERATION_ID"
	case operationIdReused = "OPERATION_ID_REUSED"
	case operationOutcomeNotFound = "OPERATION_OUTCOME_NOT_FOUND"
	case vaultKeySuperseded = "VAULT_KEY_SUPERSEDED"
	case alreadyVaultMember = "ALREADY_VAULT_MEMBER"
	case recentSignInRequired = "RECENT_SIGN_IN_REQUIRED"
}

struct LocalDataAccount: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var displayIdentity: AccountDisplayIdentity?
	var unsentChanges: Int?
}

enum ObservationRequest: Encodable, Hashable, Sendable, Unprinted {
	case runtimeStatus(accountId: String?)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .runtimeStatus(accountId):
			try fields.encode("runtimeStatus", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case accountId, type
	}
}

struct OfflineStatus: Decodable, Hashable, Sendable, Unprinted {
	var completeAt: String?
}

struct RuntimeError: Decodable, Hashable, Sendable, Unprinted {
	var code: RuntimeErrorCode
	var message: String
	var teamPageProblem: TeamPageProblem? = nil
}

enum RuntimeErrorCode: String, Decodable, Hashable, Sendable {
	case runtimeClosed = "RUNTIME_CLOSED"
	case cancelled = "CANCELLED"
	case accountMissing = "ACCOUNT_MISSING"
	case accountAlreadyInstalled = "ACCOUNT_ALREADY_INSTALLED"
	case authenticationRequired = "AUTHENTICATION_REQUIRED"
	case authenticationUnavailable = "AUTHENTICATION_UNAVAILABLE"
	case credentialUnavailable = "CREDENTIAL_UNAVAILABLE"
	case storageUnavailable = "STORAGE_UNAVAILABLE"
	case retryableTransport = "RETRYABLE_TRANSPORT"
	case versionEvidenceUnavailable = "VERSION_EVIDENCE_UNAVAILABLE"
	case authorityMissing = "AUTHORITY_MISSING"
	case accessDenied = "ACCESS_DENIED"
	case readOnly = "READ_ONLY"
	case quotaExceeded = "QUOTA_EXCEEDED"
	case sizeRejected = "SIZE_REJECTED"
	case sourceFailure = "SOURCE_FAILURE"
	case sinkFailure = "SINK_FAILURE"
	case invariantViolation = "INVARIANT_VIOLATION"
	case recipientKeyChanged = "RECIPIENT_KEY_CHANGED"
	case credentialsRejected = "CREDENTIALS_REJECTED"
	case accountDeleted = "ACCOUNT_DELETED"
	case notApplied = "NOT_APPLIED"
	case outcomeUnknown = "OUTCOME_UNKNOWN"
	case rateLimited = "RATE_LIMITED"
	case connectionRequired = "CONNECTION_REQUIRED"
	case vaultKeySuperseded = "VAULT_KEY_SUPERSEDED"
	case vaultMembersChanged = "VAULT_MEMBERS_CHANGED"
	case vaultKeyUnconfirmed = "VAULT_KEY_UNCONFIRMED"
	case travelModeOn = "TRAVEL_MODE_ON"
}

enum RuntimeOutcome: Decodable, Hashable, Sendable, Unprinted {
	case succeeded(RuntimeResponse)
	case failed(RuntimeError)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "succeeded": self = try .succeeded(fields.decode(RuntimeResponse.self, forKey: .value))
		case "failed": self = try .failed(fields.decode(RuntimeError.self, forKey: .value))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "RuntimeOutcome"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case type, value
	}
}

enum RuntimeProjection: Decodable, Hashable, Sendable, Unprinted {
	case runtimeStatus(RuntimeStatusProjection)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "runtimeStatus": self = try .runtimeStatus(fields.decode(RuntimeStatusProjection.self, forKey: .value))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "RuntimeProjection"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case type, value
	}
}

enum RuntimeRequest: Encodable, Hashable, Sendable, Unprinted {
	case inspectLocalData
	case resetLocalData
	case signIn(email: String, insecureTransportConfirmed: Bool, masterPassword: String, secretKey: String, serverUrl: String)
	case biometricUnlock(accountId: String, promptMessage: String)
	case quickUnlock(accountId: String, masterPassword: String)
	case lock(accountId: String)
	case signOut(accountId: String)
	case removeAccount(accountId: String)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case .inspectLocalData:
			try fields.encode("inspectLocalData", forKey: .type)
		case .resetLocalData:
			try fields.encode("resetLocalData", forKey: .type)
		case let .signIn(email, insecureTransportConfirmed, masterPassword, secretKey, serverUrl):
			try fields.encode("signIn", forKey: .type)
			try fields.encode(email, forKey: .email)
			try fields.encode(insecureTransportConfirmed, forKey: .insecureTransportConfirmed)
			try fields.encode(masterPassword, forKey: .masterPassword)
			try fields.encode(secretKey, forKey: .secretKey)
			try fields.encode(serverUrl, forKey: .serverUrl)
		case let .biometricUnlock(accountId, promptMessage):
			try fields.encode("biometricUnlock", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(promptMessage, forKey: .promptMessage)
		case let .quickUnlock(accountId, masterPassword):
			try fields.encode("quickUnlock", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(masterPassword, forKey: .masterPassword)
		case let .lock(accountId):
			try fields.encode("lock", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .signOut(accountId):
			try fields.encode("signOut", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .removeAccount(accountId):
			try fields.encode("removeAccount", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case accountId, email, insecureTransportConfirmed, masterPassword, promptMessage, secretKey, serverUrl, type
	}
}

enum RuntimeResponse: Decodable, Hashable, Sendable, Unprinted {
	case biometricUnlock(accounts: [BiometricAccountUnlock])
	case localData(accounts: [LocalDataAccount])
	case localDataReset
	case signedIn(accountId: String, userId: String)
	case accessChanged(access: AccountAccessState, accountId: String)
	case teardown(failures: [TeardownPhase] = [], scope: TeardownScope, status: TeardownStatus)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "biometricUnlock": self = try .biometricUnlock(accounts: fields.decode([BiometricAccountUnlock].self, forKey: .accounts))
		case "localData": self = try .localData(accounts: fields.decode([LocalDataAccount].self, forKey: .accounts))
		case "localDataReset": self = .localDataReset
		case "signedIn": self = try .signedIn(accountId: fields.decode(String.self, forKey: .accountId), userId: fields.decode(String.self, forKey: .userId))
		case "accessChanged": self = try .accessChanged(access: fields.decode(AccountAccessState.self, forKey: .access), accountId: fields.decode(String.self, forKey: .accountId))
		case "teardown": self = try .teardown(failures: fields.decodeIfPresent([TeardownPhase].self, forKey: .failures) ?? [], scope: fields.decode(TeardownScope.self, forKey: .scope), status: fields.decode(TeardownStatus.self, forKey: .status))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "RuntimeResponse"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case access, accountId, accounts, failures, scope, status, type, userId
	}
}

struct RuntimeStatusProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String?
	var accounts: [AccountStatus]
	var closed: Bool
	var revision: String
}

struct TeamPageFieldError: Decodable, Hashable, Sendable, Unprinted {
	var code: String
	var pointer: String
}

struct TeamPageProblem: Decodable, Hashable, Sendable, Unprinted {
	var code: ErrorCode
	var fieldErrors: [TeamPageFieldError]
	var message: String
	var requestId: String
	var retryAfterSeconds: Int?
	var retryable: Bool
	var status: Int
}

enum TeardownPhase: String, Decodable, Hashable, Sendable {
	case platformStorage
	case replica
}

enum TeardownScope: Decodable, Hashable, Sendable, Unprinted {
	case account(accountId: String)
	case device

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "account": self = try .account(accountId: fields.decode(String.self, forKey: .accountId))
		case "device": self = .device
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "TeardownScope"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case accountId, type
	}
}

enum TeardownStatus: String, Decodable, Hashable, Sendable {
	case complete
	case incomplete
}
