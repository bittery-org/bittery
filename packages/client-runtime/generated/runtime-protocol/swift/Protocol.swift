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

enum AccountDeletionOutcome: Decodable, Hashable, Sendable, Unprinted {
	case deleted(failures: [TeardownPhase] = [])
	case confirmationEmailMismatch
	case blocked

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "deleted": self = try .deleted(failures: fields.decodeIfPresent([TeardownPhase].self, forKey: .failures) ?? [])
		case "confirmationEmailMismatch": self = .confirmationEmailMismatch
		case "blocked": self = .blocked
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "AccountDeletionOutcome"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case failures, type
	}
}

struct AccountDisplayIdentity: Decodable, Hashable, Sendable, Unprinted {
	var email: String
	var name: String
	var pictureKey: String? = nil
	var secretKeyHint: String
	var serverUrl: String
	var teamAvatarUrl: String?
	var teamName: String?
	var usesDesktopServer: Bool? = nil
}

enum AccountKeyKind: String, Encodable, Hashable, Sendable {
	case secretKey
	case recoveryKey
}

struct AccountStatus: Decodable, Hashable, Sendable, Unprinted {
	var access: AccountAccessState
	var accountId: String
	var displayIdentity: AccountDisplayIdentity? = nil
	var hidesWebsiteIcons: Bool = false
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
		hidesWebsiteIcons = try fields.decodeIfPresent(Bool.self, forKey: .hidesWebsiteIcons) ?? false
		lostChanges = try fields.decodeIfPresent(Int.self, forKey: .lostChanges) ?? 0
		offline = try fields.decodeIfPresent(OfflineStatus.self, forKey: .offline)
		replicaRevision = try fields.decode(String.self, forKey: .replicaRevision)
		unsavedChanges = try fields.decodeIfPresent(Int.self, forKey: .unsavedChanges) ?? 0
		unsentChanges = try fields.decodeIfPresent(Int.self, forKey: .unsentChanges) ?? 0
		waitingReason = try fields.decodeIfPresent(AccountWaitingReason.self, forKey: .waitingReason)
	}

	private enum CodingKeys: String, CodingKey {
		case access, accountId, displayIdentity, hidesWebsiteIcons, lostChanges, offline, replicaRevision, unsavedChanges, unsentChanges, waitingReason
	}
}

struct AccountUnlockResult: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var failure: RuntimeErrorCode?
}

enum AccountWaitingReason: String, Decodable, Hashable, Sendable {
	case reauthenticationRequired
	case deviceSignedOut
	case removedFromTeam
	case accountDeleted
	case serverClosed
	case serverKeyMismatch
}

struct Address: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var city: String
	var country: String
	var id: String
	var state: String
	var street: String
	var zip: String
}

struct AppOfLogin: Decodable, Hashable, Sendable, Unprinted {
	var name: String
	var packageName: String
}

struct AttachmentProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var attachmentId: String
	var contentType: String
	var createdAt: String
	var fileSize: Int
	var itemId: String
	var name: String
	var uploadedBy: String
	var vaultId: String
}

struct AuthenticatorItemData: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var customFields: [CustomField] = []
	var linkedItemId: String? = nil
	var notes: String? = nil
	var tags: [String] = []
	var title: String
	var totpAccountName: String? = nil
	var totpAlgorithm: TotpAlgorithm? = nil
	var totpDigits: Int? = nil
	var totpIssuer: String? = nil
	var totpPeriod: Int? = nil
	var totpSecret: String
}

extension AuthenticatorItemData {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		customFields = try fields.decodeIfPresent([CustomField].self, forKey: .customFields) ?? []
		linkedItemId = try fields.decodeIfPresent(String.self, forKey: .linkedItemId)
		notes = try fields.decodeIfPresent(String.self, forKey: .notes)
		tags = try fields.decodeIfPresent([String].self, forKey: .tags) ?? []
		title = try fields.decode(String.self, forKey: .title)
		totpAccountName = try fields.decodeIfPresent(String.self, forKey: .totpAccountName)
		totpAlgorithm = try fields.decodeIfPresent(TotpAlgorithm.self, forKey: .totpAlgorithm)
		totpDigits = try fields.decodeIfPresent(Int.self, forKey: .totpDigits)
		totpIssuer = try fields.decodeIfPresent(String.self, forKey: .totpIssuer)
		totpPeriod = try fields.decodeIfPresent(Int.self, forKey: .totpPeriod)
		totpSecret = try fields.decode(String.self, forKey: .totpSecret)
	}

	private enum CodingKeys: String, CodingKey {
		case customFields, linkedItemId, notes, tags, title, totpAccountName, totpAlgorithm, totpDigits, totpIssuer, totpPeriod, totpSecret
	}
}

struct BiometricAccountAvailability: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var enabled: Bool
	var failure: BiometricFailure?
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

struct BiometricHardware: Decodable, Hashable, Sendable, Unprinted {
	var hasHardware: Bool
	var isEnrolled: Bool
	var kind: BiometricKind?
}

enum BiometricKind: String, Decodable, Hashable, Sendable {
	case touchId
	case faceId
	case windowsHello
	case fingerprint
	case face
	case other
}

enum CardScheme: String, Decodable, Hashable, Sendable {
	case visa
	case mastercard
}

struct CreateShareDraft: Encodable, Hashable, Sendable, Unprinted {
	var accessMode: ShareLinkAccessMode
	var allowedEmail: String? = nil
	var expiresIn: ShareExpiration
	var includeOneTimeSecret: Bool
	var isOneTimeUse: Bool
	var showSenderName: Bool
}

enum CreateVaultType: String, Encodable, Hashable, Sendable {
	case personal
	case shared
}

struct CreatedPasskey: Decodable, Hashable, Sendable, Unprinted {
	var attestationObject: String
	var authenticatorData: String
	var clientDataJson: String
	var credentialId: String
	var publicKey: String
	var transports: [String]
}

struct CreatedShareLink: Decodable, Hashable, Sendable, Unprinted {
	var expiresAt: String
	var shareUrl: String
}

enum CredentialChange: Encodable, Hashable, Sendable, Unprinted {
	case masterPassword(newMasterPassword: String)
	case email(code: String?, newEmail: String)
	case secretKey
	case recoveryKey

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .masterPassword(newMasterPassword):
			try fields.encode("masterPassword", forKey: .type)
			try fields.encode(newMasterPassword, forKey: .newMasterPassword)
		case let .email(code, newEmail):
			try fields.encode("email", forKey: .type)
			try fields.encode(code, forKey: .code)
			try fields.encode(newEmail, forKey: .newEmail)
		case .secretKey:
			try fields.encode("secretKey", forKey: .type)
		case .recoveryKey:
			try fields.encode("recoveryKey", forKey: .type)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case code, newEmail, newMasterPassword, type
	}
}

struct CreditCardItemData: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var billingAddress: String? = nil
	var cardNumber: String? = nil
	var cardholderName: String? = nil
	var customFields: [CustomField] = []
	var cvv: String? = nil
	var expiryDate: String? = nil
	var notes: String? = nil
	var pin: String? = nil
	var tags: [String] = []
	var title: String
	var totpAccountName: String? = nil
	var totpAlgorithm: TotpAlgorithm? = nil
	var totpDigits: Int? = nil
	var totpIssuer: String? = nil
	var totpPeriod: Int? = nil
	var totpSecret: String? = nil
}

extension CreditCardItemData {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		billingAddress = try fields.decodeIfPresent(String.self, forKey: .billingAddress)
		cardNumber = try fields.decodeIfPresent(String.self, forKey: .cardNumber)
		cardholderName = try fields.decodeIfPresent(String.self, forKey: .cardholderName)
		customFields = try fields.decodeIfPresent([CustomField].self, forKey: .customFields) ?? []
		cvv = try fields.decodeIfPresent(String.self, forKey: .cvv)
		expiryDate = try fields.decodeIfPresent(String.self, forKey: .expiryDate)
		notes = try fields.decodeIfPresent(String.self, forKey: .notes)
		pin = try fields.decodeIfPresent(String.self, forKey: .pin)
		tags = try fields.decodeIfPresent([String].self, forKey: .tags) ?? []
		title = try fields.decode(String.self, forKey: .title)
		totpAccountName = try fields.decodeIfPresent(String.self, forKey: .totpAccountName)
		totpAlgorithm = try fields.decodeIfPresent(TotpAlgorithm.self, forKey: .totpAlgorithm)
		totpDigits = try fields.decodeIfPresent(Int.self, forKey: .totpDigits)
		totpIssuer = try fields.decodeIfPresent(String.self, forKey: .totpIssuer)
		totpPeriod = try fields.decodeIfPresent(Int.self, forKey: .totpPeriod)
		totpSecret = try fields.decodeIfPresent(String.self, forKey: .totpSecret)
	}

	private enum CodingKeys: String, CodingKey {
		case billingAddress, cardNumber, cardholderName, customFields, cvv, expiryDate, notes, pin, tags, title, totpAccountName, totpAlgorithm, totpDigits, totpIssuer, totpPeriod, totpSecret
	}
}

struct CurrentUserData: Decodable, Hashable, Sendable, Unprinted {
	var hasRecoveryKey: Bool
	var kitCheckedAt: String? = nil
	var passwordChangedAt: String
	var recoveryKeyCreatedAt: String? = nil
	var role: TeamRole
}

struct CustomField: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var id: String
	var label: String
	var type: CustomFieldKind
	var value: String
}

enum CustomFieldKind: String, Encodable, Decodable, Hashable, Sendable {
	case text
	case password
	case email
	case url
}

struct DeviceSession: Decodable, Hashable, Sendable, Unprinted {
	var browserName: String?
	var browserVersion: String?
	var createdAt: String
	var deviceName: String?
	var id: String
	var ipAddress: String?
	var isCurrentSession: Bool
	var lastActiveAt: String
	var osName: String?
	var platform: String
}

enum DraftPlace: Encodable, Decodable, Hashable, Sendable, Unprinted {
	case new(category: ItemCategory)
	case item(itemId: String)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "new": self = try .new(category: fields.decode(ItemCategory.self, forKey: .category))
		case "item": self = try .item(itemId: fields.decode(String.self, forKey: .itemId))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "DraftPlace"))
		}
	}

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .new(category):
			try fields.encode("new", forKey: .type)
			try fields.encode(category, forKey: .category)
		case let .item(itemId):
			try fields.encode("item", forKey: .type)
			try fields.encode(itemId, forKey: .itemId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case category, itemId, type
	}
}

enum DuplicateSourceGuard: Encodable, Decodable, Hashable, Sendable, Unprinted {
	case authoritative(itemVersion: Int)
	case acceptedOverlay(operationId: String)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "authoritative": self = try .authoritative(itemVersion: fields.decode(Int.self, forKey: .itemVersion))
		case "acceptedOverlay": self = try .acceptedOverlay(operationId: fields.decode(String.self, forKey: .operationId))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "DuplicateSourceGuard"))
		}
	}

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .authoritative(itemVersion):
			try fields.encode("authoritative", forKey: .type)
			try fields.encode(itemVersion, forKey: .itemVersion)
		case let .acceptedOverlay(operationId):
			try fields.encode("acceptedOverlay", forKey: .type)
			try fields.encode(operationId, forKey: .operationId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case itemVersion, operationId, type
	}
}

enum EditableItemDraft: Encodable, Hashable, Sendable, Unprinted {
	case login(data: EditableLoginItemData)
	case secureNote(data: SecureNoteItemData)
	case creditCard(data: CreditCardItemData)
	case identity(data: IdentityItemData)
	case authenticator(data: AuthenticatorItemData)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .login(data):
			try fields.encode("login", forKey: .category)
			try fields.encode(data, forKey: .data)
		case let .secureNote(data):
			try fields.encode("secure-note", forKey: .category)
			try fields.encode(data, forKey: .data)
		case let .creditCard(data):
			try fields.encode("credit-card", forKey: .category)
			try fields.encode(data, forKey: .data)
		case let .identity(data):
			try fields.encode("identity", forKey: .category)
			try fields.encode(data, forKey: .data)
		case let .authenticator(data):
			try fields.encode("authenticator", forKey: .category)
			try fields.encode(data, forKey: .data)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case category, data
	}
}

struct EditableLoginItemData: Encodable, Hashable, Sendable, Unprinted {
	var customFields: [CustomField] = []
	var note: String? = nil
	var notes: String? = nil
	var password: String? = nil
	var tags: [String] = []
	var title: String
	var totpAccountName: String? = nil
	var totpAlgorithm: TotpAlgorithm? = nil
	var totpDigits: Int? = nil
	var totpIssuer: String? = nil
	var totpPeriod: Int? = nil
	var totpSecret: String? = nil
	var url: String? = nil
	var urls: [String] = []
	var username: String? = nil
}

struct EmergencyKit: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var email: String
	var recoveryKey: String? = nil
	var secretKey: String? = nil
	var serverUrl: String
}

struct EndedAccess: Decodable, Hashable, Sendable, Unprinted {
	var endedAt: String
	var vaultId: String
}

enum ErrorCode: String, Decodable, Hashable, Sendable {
	case internalError = "INTERNAL_ERROR"
	case badRequest = "BAD_REQUEST"
	case notFound = "NOT_FOUND"
	case forbidden = "FORBIDDEN"
	case unauthorized = "UNAUTHORIZED"
	case deviceSignedOut = "DEVICE_SIGNED_OUT"
	case removedFromTeam = "REMOVED_FROM_TEAM"
	case accountDeleted = "ACCOUNT_DELETED"
	case serverClosed = "SERVER_CLOSED"
	case serverNameUnknown = "SERVER_NAME_UNKNOWN"
	case shareLinksDisabled = "SHARE_LINKS_DISABLED"
	case conflict = "CONFLICT"
	case rateLimited = "RATE_LIMITED"
	case payloadTooLarge = "PAYLOAD_TOO_LARGE"
	case fileLimitReached = "FILE_LIMIT_REACHED"
	case invalidRequest = "INVALID_REQUEST"
	case unsupportedMediaType = "UNSUPPORTED_MEDIA_TYPE"
	case preconditionRequired = "PRECONDITION_REQUIRED"
	case apiRouteNotFound = "API_ROUTE_NOT_FOUND"
	case methodNotAllowed = "METHOD_NOT_ALLOWED"
	case invalidQuery = "INVALID_QUERY"
	case invalidPageLimit = "INVALID_PAGE_LIMIT"
	case invalidLimit = "INVALID_LIMIT"
	case invalidCursor = "INVALID_CURSOR"
	case invalidIfMatch = "INVALID_IF_MATCH"
	case invalidVersion = "INVALID_VERSION"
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
	case accountLocked = "ACCOUNT_LOCKED"
}

struct FilledValue: Decodable, Hashable, Sendable, Unprinted {
	var text: String
	var value: PageValue
}

struct FormDraft: Decodable, Hashable, Sendable, Unprinted {
	var content: String
	var place: DraftPlace
	var vaultId: String
}

struct FormerMember: Decodable, Hashable, Sendable, Unprinted {
	var handled: Int
	var name: String
	var passwords: [SeenPassword]
	var userId: String
	var vaults: [EndedAccess]
}

struct GivenAccess: Decodable, Hashable, Sendable, Unprinted {
	var refused: RuntimeErrorCode?
	var userId: String
	var vaultId: String
}

struct HitReason: Decodable, Hashable, Sendable, Unprinted {
	var after: String
	var before: String
	var found: String
}

struct IdentityItemData: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var addresses: [Address] = []
	var customFields: [CustomField] = []
	var dateOfBirth: String? = nil
	var driversLicense: String? = nil
	var email: String? = nil
	var firstName: String? = nil
	var identityCardNumber: String? = nil
	var lastName: String? = nil
	var middleName: String? = nil
	var notes: String? = nil
	var passportNumber: String? = nil
	var phoneNumbers: [PhoneNumber] = []
	var ssn: String? = nil
	var tags: [String] = []
	var title: String
	var totpAccountName: String? = nil
	var totpAlgorithm: TotpAlgorithm? = nil
	var totpDigits: Int? = nil
	var totpIssuer: String? = nil
	var totpPeriod: Int? = nil
	var totpSecret: String? = nil
}

extension IdentityItemData {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		addresses = try fields.decodeIfPresent([Address].self, forKey: .addresses) ?? []
		customFields = try fields.decodeIfPresent([CustomField].self, forKey: .customFields) ?? []
		dateOfBirth = try fields.decodeIfPresent(String.self, forKey: .dateOfBirth)
		driversLicense = try fields.decodeIfPresent(String.self, forKey: .driversLicense)
		email = try fields.decodeIfPresent(String.self, forKey: .email)
		firstName = try fields.decodeIfPresent(String.self, forKey: .firstName)
		identityCardNumber = try fields.decodeIfPresent(String.self, forKey: .identityCardNumber)
		lastName = try fields.decodeIfPresent(String.self, forKey: .lastName)
		middleName = try fields.decodeIfPresent(String.self, forKey: .middleName)
		notes = try fields.decodeIfPresent(String.self, forKey: .notes)
		passportNumber = try fields.decodeIfPresent(String.self, forKey: .passportNumber)
		phoneNumbers = try fields.decodeIfPresent([PhoneNumber].self, forKey: .phoneNumbers) ?? []
		ssn = try fields.decodeIfPresent(String.self, forKey: .ssn)
		tags = try fields.decodeIfPresent([String].self, forKey: .tags) ?? []
		title = try fields.decode(String.self, forKey: .title)
		totpAccountName = try fields.decodeIfPresent(String.self, forKey: .totpAccountName)
		totpAlgorithm = try fields.decodeIfPresent(TotpAlgorithm.self, forKey: .totpAlgorithm)
		totpDigits = try fields.decodeIfPresent(Int.self, forKey: .totpDigits)
		totpIssuer = try fields.decodeIfPresent(String.self, forKey: .totpIssuer)
		totpPeriod = try fields.decodeIfPresent(Int.self, forKey: .totpPeriod)
		totpSecret = try fields.decodeIfPresent(String.self, forKey: .totpSecret)
	}

	private enum CodingKeys: String, CodingKey {
		case addresses, customFields, dateOfBirth, driversLicense, email, firstName, identityCardNumber, lastName, middleName, notes, passportNumber, phoneNumbers, ssn, tags, title, totpAccountName, totpAlgorithm, totpDigits, totpIssuer, totpPeriod, totpSecret
	}
}

struct ImportUpload: Encodable, Hashable, Sendable, Unprinted {
	var claimedIds: [String]
	var deflated: Bool
	var isShared: Bool
	var retry: Bool
	var size: Int
}

enum InvitationAdminAction: String, Decodable, Hashable, Sendable {
	case cancel
	case resend
}

enum InvitationStatus: String, Decodable, Hashable, Sendable {
	case pending
	case accepted
	case declined
	case expired
}

enum ItemAuthor: Decodable, Hashable, Sendable, Unprinted {
	case you
	case member(name: String)
	case formerMember

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "you": self = .you
		case "member": self = try .member(name: fields.decode(String.self, forKey: .name))
		case "formerMember": self = .formerMember
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "ItemAuthor"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case name, type
	}
}

enum ItemCategory: String, Encodable, Decodable, Hashable, Sendable {
	case login
	case secureNote = "secure-note"
	case creditCard = "credit-card"
	case identity
	case authenticator
}

enum ItemDetail: Decodable, Hashable, Sendable, Unprinted {
	case text(String)
	case cardEnd(String)
	case secureNote

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "text": self = try .text(fields.decode(String.self, forKey: .value))
		case "cardEnd": self = try .cardEnd(fields.decode(String.self, forKey: .value))
		case "secureNote": self = .secureNote
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "ItemDetail"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case type, value
	}
}

enum ItemDraftField: String, Decodable, Hashable, Sendable {
	case title
	case cardNumber
	case expiryDate
	case dateOfBirth
	case totpSecret
}

struct ItemDuplicateGuard: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var incarnationId: String
	var lockEpoch: String
	var source: DuplicateSourceGuard
	var sourceItemId: String
	var vaultId: String
}

struct ItemEditGuard: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var contentId: String
	var itemId: String
	var vaultId: String
}

enum ItemHeading: Decodable, Hashable, Sendable, Unprinted {
	case inVault(vaultId: String)
	case letter(letter: String)
	case today
	case yesterday
	case lastWeek
	case month(isNow: Bool, month: Int, year: Int)
	case neverUsed

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "inVault": self = try .inVault(vaultId: fields.decode(String.self, forKey: .vaultId))
		case "letter": self = try .letter(letter: fields.decode(String.self, forKey: .letter))
		case "today": self = .today
		case "yesterday": self = .yesterday
		case "lastWeek": self = .lastWeek
		case "month": self = try .month(isNow: fields.decode(Bool.self, forKey: .isNow), month: fields.decode(Int.self, forKey: .month), year: fields.decode(Int.self, forKey: .year))
		case "neverUsed": self = .neverUsed
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "ItemHeading"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case isNow, letter, month, type, vaultId, year
	}
}

struct ItemHit: Decodable, Hashable, Sendable, Unprinted {
	var item: ListedItem
	var reason: HitReason? = nil
}

struct ItemListProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var sections: [ItemSection]
	var sorting: ItemSorting
	var unreadable: Int
	var usedSections: Int
}

enum ItemPlace: Encodable, Hashable, Sendable, Unprinted {
	case everything
	case favorites
	case vault(vaultId: String)
	case tag(tag: String)
	case trash

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case .everything:
			try fields.encode("everything", forKey: .type)
		case .favorites:
			try fields.encode("favorites", forKey: .type)
		case let .vault(vaultId):
			try fields.encode("vault", forKey: .type)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .tag(tag):
			try fields.encode("tag", forKey: .type)
			try fields.encode(tag, forKey: .tag)
		case .trash:
			try fields.encode("trash", forKey: .type)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case tag, type, vaultId
	}
}

struct ItemPlacesProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var itemCount: Int
	var nextVaultColor: VaultColor
	var recentVaultIds: [String]
	var tags: [TagLook]
	var unsaved: [UnsavedChange] = []
	var vaults: [VaultProjection]
}

extension ItemPlacesProjection {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		accountId = try fields.decode(String.self, forKey: .accountId)
		itemCount = try fields.decode(Int.self, forKey: .itemCount)
		nextVaultColor = try fields.decode(VaultColor.self, forKey: .nextVaultColor)
		recentVaultIds = try fields.decode([String].self, forKey: .recentVaultIds)
		tags = try fields.decode([TagLook].self, forKey: .tags)
		unsaved = try fields.decodeIfPresent([UnsavedChange].self, forKey: .unsaved) ?? []
		vaults = try fields.decode([VaultProjection].self, forKey: .vaults)
	}

	private enum CodingKeys: String, CodingKey {
		case accountId, itemCount, nextVaultColor, recentVaultIds, tags, unsaved, vaults
	}
}

struct ItemProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var attachments: [AttachmentProjection] = []
	var changedBy: ItemAuthor
	var createdAt: String
	var data: PublicItemDraft
	var deletedAt: String? = nil
	var duplicateSourceGuard: ItemDuplicateGuard? = nil
	var editGuard: ItemEditGuard? = nil
	var favorite: Bool
	var hasTotp: Bool = false
	var itemId: String
	var ownVersion: OwnVersion? = nil
	var status: ItemProjectionStatus
	var unsaved: UnsavedMark? = nil
	var updatedAt: String
	var vaultId: String
}

extension ItemProjection {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		accountId = try fields.decode(String.self, forKey: .accountId)
		attachments = try fields.decodeIfPresent([AttachmentProjection].self, forKey: .attachments) ?? []
		changedBy = try fields.decode(ItemAuthor.self, forKey: .changedBy)
		createdAt = try fields.decode(String.self, forKey: .createdAt)
		data = try fields.decode(PublicItemDraft.self, forKey: .data)
		deletedAt = try fields.decodeIfPresent(String.self, forKey: .deletedAt)
		duplicateSourceGuard = try fields.decodeIfPresent(ItemDuplicateGuard.self, forKey: .duplicateSourceGuard)
		editGuard = try fields.decodeIfPresent(ItemEditGuard.self, forKey: .editGuard)
		favorite = try fields.decode(Bool.self, forKey: .favorite)
		hasTotp = try fields.decodeIfPresent(Bool.self, forKey: .hasTotp) ?? false
		itemId = try fields.decode(String.self, forKey: .itemId)
		ownVersion = try fields.decodeIfPresent(OwnVersion.self, forKey: .ownVersion)
		status = try fields.decode(ItemProjectionStatus.self, forKey: .status)
		unsaved = try fields.decodeIfPresent(UnsavedMark.self, forKey: .unsaved)
		updatedAt = try fields.decode(String.self, forKey: .updatedAt)
		vaultId = try fields.decode(String.self, forKey: .vaultId)
	}

	private enum CodingKeys: String, CodingKey {
		case accountId, attachments, changedBy, createdAt, data, deletedAt, duplicateSourceGuard, editGuard, favorite, hasTotp, itemId, ownVersion, status, unsaved, updatedAt, vaultId
	}
}

enum ItemProjectionStatus: String, Decodable, Hashable, Sendable {
	case pending
	case authoritative
	case failed
}

struct ItemSearchResult: Decodable, Hashable, Sendable, Unprinted {
	var deleted: [ListedItem]
	var elsewhere: [ItemHit]
	var elsewhereCount: Int
	var here: [ItemHit]
	var hereCount: Int
	var isPlaceMeant: Bool
	var marked: String
	var near: [ListedItem]
	var tags: [String]
	var vaults: [VaultHit]
}

struct ItemSection: Decodable, Hashable, Sendable, Unprinted {
	var heading: ItemHeading? = nil
	var items: [ListedItem]
}

enum ItemSorting: String, Encodable, Decodable, Hashable, Sendable {
	case byVault
	case byUse
	case byName
	case byChange
}

enum ItemStep: String, Encodable, Decodable, Hashable, Sendable {
	case username
	case password
	case code
	case number
	case expiry
	case cvv
	case note
	case postalAddress
	case address
}

struct ItemSuggestions: Decodable, Hashable, Sendable, Unprinted {
	var firstName: String? = nil
	var lastName: String? = nil
	var title: String? = nil
	var usernames: [String]
	var website: String? = nil
}

struct KeyWords: Decodable, Hashable, Sendable, Unprinted {
	var de: [String]
	var en: [String]
}

struct LeakProgress: Decodable, Hashable, Sendable, Unprinted {
	var checkedAt: String? = nil
	var isOn: Bool
	var unchecked: Int
}

struct ListedItem: Decodable, Hashable, Sendable, Unprinted {
	var card: CardScheme? = nil
	var category: ItemCategory
	var deletedAt: String? = nil
	var detail: ItemDetail? = nil
	var favorite: Bool
	var itemId: String
	var status: ItemProjectionStatus
	var steps: [ItemStep]
	var title: String
	var vaultId: String
	var website: String? = nil
}

struct LocalDataAccount: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var displayIdentity: AccountDisplayIdentity?
	var unsentChanges: Int?
}

struct LoginForPage: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var address: String
	var canAddAddress: Bool
	var isExact: Bool
	var itemId: String
	var losesEncryption: Bool
	var otherPeople: Int
	var title: String
	var userName: String
	var vaultId: String
	var vaultName: String
}

enum LoginSuggestion: Decodable, Hashable, Sendable, Unprinted {
	case password(itemId: String, userName: String, website: String)
	case oneTimeCode(itemId: String, userName: String, website: String)
	case passkey(credentialId: String, itemId: String, rpId: String, userHandle: String, userName: String)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "password": self = try .password(itemId: fields.decode(String.self, forKey: .itemId), userName: fields.decode(String.self, forKey: .userName), website: fields.decode(String.self, forKey: .website))
		case "oneTimeCode": self = try .oneTimeCode(itemId: fields.decode(String.self, forKey: .itemId), userName: fields.decode(String.self, forKey: .userName), website: fields.decode(String.self, forKey: .website))
		case "passkey": self = try .passkey(credentialId: fields.decode(String.self, forKey: .credentialId), itemId: fields.decode(String.self, forKey: .itemId), rpId: fields.decode(String.self, forKey: .rpId), userHandle: fields.decode(String.self, forKey: .userHandle), userName: fields.decode(String.self, forKey: .userName))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "LoginSuggestion"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case credentialId, itemId, rpId, type, userHandle, userName, website
	}
}

struct LoginsForPage: Decodable, Hashable, Sendable, Unprinted {
	var isPortOpen: Bool = false
	var logins: [LoginForPage]
	var sameHost: [LoginForPage] = []
	var similar: SimilarLogin? = nil
}

extension LoginsForPage {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		isPortOpen = try fields.decodeIfPresent(Bool.self, forKey: .isPortOpen) ?? false
		logins = try fields.decode([LoginForPage].self, forKey: .logins)
		sameHost = try fields.decodeIfPresent([LoginForPage].self, forKey: .sameHost) ?? []
		similar = try fields.decodeIfPresent(SimilarLogin.self, forKey: .similar)
	}

	private enum CodingKeys: String, CodingKey {
		case isPortOpen, logins, sameHost, similar
	}
}

struct MadePassword: Decodable, Hashable, Sendable, Unprinted {
	var password: String
	var usedAt: String
	var waitsFor: String? = nil
	var website: String? = nil
}

enum MyInvitationAction: String, Decodable, Hashable, Sendable {
	case accept
	case decline
}

struct MyTeamInvitation: Decodable, Hashable, Sendable, Unprinted {
	var expiresAt: String
	var id: String
	var invitedBy: String
	var role: TeamRole
	var teamId: String
	var teamName: String
}

struct NamedVaultAccess: Decodable, Hashable, Sendable, Unprinted {
	var name: String
	var role: VaultRole
	var vaultId: String
}

struct NewPassword: Decodable, Hashable, Sendable, Unprinted {
	var password: String
	var recipe: PasswordRecipe
	var strength: NewPasswordStrength
}

enum NewPasswordStrength: String, Decodable, Hashable, Sendable {
	case weak
	case fair
	case strong
}

struct NewPhonePasskey: Encodable, Hashable, Sendable, Unprinted {
	var caller: PasskeyCaller
	var challenge: String
	var clientDataHash: String?
	var excluded: [String]
	var needsPerson: Bool
	var place: PasskeyPlace
	var rpId: String?
	var rpName: String
	var userDisplayName: String
	var userId: String
	var userName: String
}

enum ObservationRequest: Encodable, Hashable, Sendable, Unprinted {
	case travelMode(accountId: String)
	case writableVaultCatalog
	case itemList(accountId: String, place: ItemPlace, sorting: ItemSorting?, utcOffsetMinutes: Int)
	case itemPlaces(accountId: String)
	case passwordReport(accountId: String)
	case openItem(accountId: String, itemId: String)
	case runtimeStatus(accountId: String?)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .travelMode(accountId):
			try fields.encode("travelMode", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case .writableVaultCatalog:
			try fields.encode("writableVaultCatalog", forKey: .type)
		case let .itemList(accountId, place, sorting, utcOffsetMinutes):
			try fields.encode("itemList", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(place, forKey: .place)
			try fields.encode(sorting, forKey: .sorting)
			try fields.encode(utcOffsetMinutes, forKey: .utcOffsetMinutes)
		case let .itemPlaces(accountId):
			try fields.encode("itemPlaces", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .passwordReport(accountId):
			try fields.encode("passwordReport", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .openItem(accountId, itemId):
			try fields.encode("openItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .runtimeStatus(accountId):
			try fields.encode("runtimeStatus", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case accountId, itemId, place, sorting, type, utcOffsetMinutes
	}
}

struct OfflineStatus: Decodable, Hashable, Sendable, Unprinted {
	var completeAt: String?
}

struct OpenItemProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var item: OpenedItem? = nil
}

struct OpenedItem: Decodable, Hashable, Sendable, Unprinted {
	var apps: [AppOfLogin] = []
	var content: ItemProjection
	var listed: ListedItem
}

extension OpenedItem {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		apps = try fields.decodeIfPresent([AppOfLogin].self, forKey: .apps) ?? []
		content = try fields.decode(ItemProjection.self, forKey: .content)
		listed = try fields.decode(ListedItem.self, forKey: .listed)
	}

	private enum CodingKeys: String, CodingKey {
		case apps, content, listed
	}
}

enum OperationProjectionKind: String, Decodable, Hashable, Sendable {
	case createVault
	case updateVault
	case deleteVault
	case createItem
	case updateItem
	case setItemFavorite
	case trashItem
	case restoreItem
	case moveItem
	case permanentlyDeleteItem
	case importItems
}

struct OwnShareLink: Decodable, Hashable, Sendable, Unprinted {
	var item: SharedItemName? = nil
	var itemId: String
	var link: ShareLinkSummary
}

struct OwnVersion: Decodable, Hashable, Sendable, Unprinted {
	var changedAt: String
	var data: PublicItemDraft
	var differs: [String]
	var hasTotp: Bool = false
	var operationId: String
}

extension OwnVersion {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		changedAt = try fields.decode(String.self, forKey: .changedAt)
		data = try fields.decode(PublicItemDraft.self, forKey: .data)
		differs = try fields.decode([String].self, forKey: .differs)
		hasTotp = try fields.decodeIfPresent(Bool.self, forKey: .hasTotp) ?? false
		operationId = try fields.decode(String.self, forKey: .operationId)
	}

	private enum CodingKeys: String, CodingKey {
		case changedAt, data, differs, hasTotp, operationId
	}
}

enum PageValue: String, Encodable, Decodable, Hashable, Sendable {
	case userName
	case password
	case oneTimeCode
	case cardNumber
	case cardName
	case cardCvv
	case name
	case firstName
	case lastName
	case email
	case phone
	case street
	case city
	case state
	case postalCode
	case country
	case dateOfBirth
	case cardExpiry
}

struct PasskeyAssertion: Decodable, Hashable, Sendable, Unprinted {
	var authenticatorData: String
	var clientDataJson: String
	var credentialId: String
	var signature: String
	var userHandle: String
}

enum PasskeyCaller: Encodable, Hashable, Sendable, Unprinted {
	case browser(origin: String)
	case app(certificates: [String], packageName: String)
	case system

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .browser(origin):
			try fields.encode("browser", forKey: .type)
			try fields.encode(origin, forKey: .origin)
		case let .app(certificates, packageName):
			try fields.encode("app", forKey: .type)
			try fields.encode(certificates, forKey: .certificates)
			try fields.encode(packageName, forKey: .packageName)
		case .system:
			try fields.encode("system", forKey: .type)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case certificates, origin, packageName, type
	}
}

struct PasskeyChoice: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var credentialId: String? = nil
	var itemId: String? = nil
	var title: String
	var userName: String
	var vaultId: String
	var vaultName: String
}

enum PasskeyPlace: Encodable, Hashable, Sendable, Unprinted {
	case login(itemId: String)
	case newLogin(vaultId: String)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .login(itemId):
			try fields.encode("login", forKey: .type)
			try fields.encode(itemId, forKey: .itemId)
		case let .newLogin(vaultId):
			try fields.encode("newLogin", forKey: .type)
			try fields.encode(vaultId, forKey: .vaultId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case itemId, type, vaultId
	}
}

enum PasskeyStatus: String, Decodable, Hashable, Sendable {
	case active
	case suspect
}

enum PasskeyStatusReason: String, Decodable, Hashable, Sendable {
	case manual
	case unknownCredential = "unknown-credential"
	case signingError = "signing-error"
	case other
}

struct PasswordGroup: Decodable, Hashable, Sendable, Unprinted {
	var isAlsoWeak: Bool
	var passwords: [ReportedPassword]
	var problem: PasswordProblem
}

struct PasswordHistoryEntry: Decodable, Hashable, Sendable, Unprinted {
	var changedAt: String
	var password: String
}

enum PasswordProblem: String, Decodable, Hashable, Sendable {
	case leaked
	case reused
	case weak
}

enum PasswordRecipe: Encodable, Decodable, Hashable, Sendable, Unprinted {
	case characters(digits: Bool, length: Int, symbols: Bool)
	case words(count: Int, language: WordLanguage)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "characters": self = try .characters(digits: fields.decode(Bool.self, forKey: .digits), length: fields.decode(Int.self, forKey: .length), symbols: fields.decode(Bool.self, forKey: .symbols))
		case "words": self = try .words(count: fields.decode(Int.self, forKey: .count), language: fields.decode(WordLanguage.self, forKey: .language))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "PasswordRecipe"))
		}
	}

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .characters(digits, length, symbols):
			try fields.encode("characters", forKey: .type)
			try fields.encode(digits, forKey: .digits)
			try fields.encode(length, forKey: .length)
			try fields.encode(symbols, forKey: .symbols)
		case let .words(count, language):
			try fields.encode("words", forKey: .type)
			try fields.encode(count, forKey: .count)
			try fields.encode(language, forKey: .language)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case count, digits, language, length, symbols, type
	}
}

struct PasswordReportProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var formerMembers: [FormerMember]
	var groups: [PasswordGroup]
	var isRated: Bool
	var leaks: LeakProgress
	var seen: [ReportedPassword]
	var toChange: Int
	var total: Int
}

struct PhoneNumber: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var id: String
	var label: String
	var number: String
}

struct PhonePasskeyUse: Encodable, Hashable, Sendable, Unprinted {
	var caller: PasskeyCaller
	var challenge: String
	var clientDataHash: String?
	var credentialId: String
	var itemId: String
	var needsPerson: Bool
	var rpId: String?
}

enum Protects: String, Decodable, Hashable, Sendable {
	case money
	case home
	case server
	case domain
	case accounts
	case code
	case person
	case files
}

enum PublicItemDraft: Decodable, Hashable, Sendable, Unprinted {
	case login(data: PublicLoginItemData)
	case secureNote(data: SecureNoteItemData)
	case creditCard(data: CreditCardItemData)
	case identity(data: IdentityItemData)
	case authenticator(data: AuthenticatorItemData)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .category) {
		case "login": self = try .login(data: fields.decode(PublicLoginItemData.self, forKey: .data))
		case "secure-note": self = try .secureNote(data: fields.decode(SecureNoteItemData.self, forKey: .data))
		case "credit-card": self = try .creditCard(data: fields.decode(CreditCardItemData.self, forKey: .data))
		case "identity": self = try .identity(data: fields.decode(IdentityItemData.self, forKey: .data))
		case "authenticator": self = try .authenticator(data: fields.decode(AuthenticatorItemData.self, forKey: .data))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "PublicItemDraft"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case category, data
	}
}

struct PublicLoginItemData: Decodable, Hashable, Sendable, Unprinted {
	var customFields: [CustomField] = []
	var note: String? = nil
	var notes: String? = nil
	var passkeys: [PublicPasskey] = []
	var password: String? = nil
	var passwordHistory: [PasswordHistoryEntry] = []
	var tags: [String] = []
	var title: String
	var totpAccountName: String? = nil
	var totpAlgorithm: TotpAlgorithm? = nil
	var totpDigits: Int? = nil
	var totpIssuer: String? = nil
	var totpPeriod: Int? = nil
	var totpSecret: String? = nil
	var url: String? = nil
	var urls: [String] = []
	var username: String? = nil
}

extension PublicLoginItemData {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		customFields = try fields.decodeIfPresent([CustomField].self, forKey: .customFields) ?? []
		note = try fields.decodeIfPresent(String.self, forKey: .note)
		notes = try fields.decodeIfPresent(String.self, forKey: .notes)
		passkeys = try fields.decodeIfPresent([PublicPasskey].self, forKey: .passkeys) ?? []
		password = try fields.decodeIfPresent(String.self, forKey: .password)
		passwordHistory = try fields.decodeIfPresent([PasswordHistoryEntry].self, forKey: .passwordHistory) ?? []
		tags = try fields.decodeIfPresent([String].self, forKey: .tags) ?? []
		title = try fields.decode(String.self, forKey: .title)
		totpAccountName = try fields.decodeIfPresent(String.self, forKey: .totpAccountName)
		totpAlgorithm = try fields.decodeIfPresent(TotpAlgorithm.self, forKey: .totpAlgorithm)
		totpDigits = try fields.decodeIfPresent(Int.self, forKey: .totpDigits)
		totpIssuer = try fields.decodeIfPresent(String.self, forKey: .totpIssuer)
		totpPeriod = try fields.decodeIfPresent(Int.self, forKey: .totpPeriod)
		totpSecret = try fields.decodeIfPresent(String.self, forKey: .totpSecret)
		url = try fields.decodeIfPresent(String.self, forKey: .url)
		urls = try fields.decodeIfPresent([String].self, forKey: .urls) ?? []
		username = try fields.decodeIfPresent(String.self, forKey: .username)
	}

	private enum CodingKeys: String, CodingKey {
		case customFields, note, notes, passkeys, password, passwordHistory, tags, title, totpAccountName, totpAlgorithm, totpDigits, totpIssuer, totpPeriod, totpSecret, url, urls, username
	}
}

struct PublicPasskey: Decodable, Hashable, Sendable, Unprinted {
	var algorithm: Int
	var createdAt: String
	var credentialId: String
	var lastUsedAt: String? = nil
	var publicKey: String
	var rpId: String
	var rpName: String
	var signCount: Int
	var status: PasskeyStatus? = nil
	var statusReason: PasskeyStatusReason? = nil
	var statusUpdatedAt: String? = nil
	var transports: [String]
	var userDisplayName: String
	var userHandle: String
	var userName: String
}

struct ReportedPassword: Decodable, Hashable, Sendable, Unprinted {
	var item: ListedItem
	var length: Int
	var protects: Protects? = nil
	var sameAs: String? = nil
	var since: String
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
	case authenticationRequired = "AUTHENTICATION_REQUIRED"
	case authenticationUnavailable = "AUTHENTICATION_UNAVAILABLE"
	case credentialUnavailable = "CREDENTIAL_UNAVAILABLE"
	case storageUnavailable = "STORAGE_UNAVAILABLE"
	case retryableTransport = "RETRYABLE_TRANSPORT"
	case versionEvidenceUnavailable = "VERSION_EVIDENCE_UNAVAILABLE"
	case authorityMissing = "AUTHORITY_MISSING"
	case accessDenied = "ACCESS_DENIED"
	case readOnly = "READ_ONLY"
	case sizeRejected = "SIZE_REJECTED"
	case sourceFailure = "SOURCE_FAILURE"
	case sinkFailure = "SINK_FAILURE"
	case invariantViolation = "INVARIANT_VIOLATION"
	case recipientKeyChanged = "RECIPIENT_KEY_CHANGED"
	case credentialsRejected = "CREDENTIALS_REJECTED"
	case masterPasswordUnchanged = "MASTER_PASSWORD_UNCHANGED"
	case accountLocked = "ACCOUNT_LOCKED"
	case accountDeleted = "ACCOUNT_DELETED"
	case notApplied = "NOT_APPLIED"
	case outcomeUnknown = "OUTCOME_UNKNOWN"
	case rateLimited = "RATE_LIMITED"
	case connectionRequired = "CONNECTION_REQUIRED"
	case serverClosed = "SERVER_CLOSED"
	case serverKeyMismatch = "SERVER_KEY_MISMATCH"
	case serverNameUnknown = "SERVER_NAME_UNKNOWN"
	case vaultKeySuperseded = "VAULT_KEY_SUPERSEDED"
	case vaultMembersChanged = "VAULT_MEMBERS_CHANGED"
	case vaultHasChanged = "VAULT_HAS_CHANGED"
	case vaultKeyUnconfirmed = "VAULT_KEY_UNCONFIRMED"
	case travelModeOn = "TRAVEL_MODE_ON"
	case vaultNotCreated = "VAULT_NOT_CREATED"
	case fileTooLarge = "FILE_TOO_LARGE"
	case fileLimitReached = "FILE_LIMIT_REACHED"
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
	case travelMode(TravelModeProjection)
	case writableVaultCatalog(WritableVaultCatalogProjection)
	case itemList(ItemListProjection)
	case itemPlaces(ItemPlacesProjection)
	case passwordReport(PasswordReportProjection)
	case openItem(OpenItemProjection)
	case runtimeStatus(RuntimeStatusProjection)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "travelMode": self = try .travelMode(fields.decode(TravelModeProjection.self, forKey: .value))
		case "writableVaultCatalog": self = try .writableVaultCatalog(fields.decode(WritableVaultCatalogProjection.self, forKey: .value))
		case "itemList": self = try .itemList(fields.decode(ItemListProjection.self, forKey: .value))
		case "itemPlaces": self = try .itemPlaces(fields.decode(ItemPlacesProjection.self, forKey: .value))
		case "passwordReport": self = try .passwordReport(fields.decode(PasswordReportProjection.self, forKey: .value))
		case "openItem": self = try .openItem(fields.decode(OpenItemProjection.self, forKey: .value))
		case "runtimeStatus": self = try .runtimeStatus(fields.decode(RuntimeStatusProjection.self, forKey: .value))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "RuntimeProjection"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case type, value
	}
}

enum RuntimeRequest: Encodable, Hashable, Sendable, Unprinted {
	case giveAccess(accountId: String, userIds: [String], vaults: [VaultAccess])
	case dismissWaitingVault(accountId: String, userId: String, vaultId: String)
	case hideFormerMember(accountId: String, userId: String)
	case readKeyWords(accountId: String, userId: String?)
	case updateTeamMemberRole(accountId: String, role: TeamRole, teamId: String, userId: String)
	case leaveTeam(accountId: String, teamId: String)
	case removeTeamMember(accountId: String, lockAccount: Bool, teamId: String, userId: String)
	case unlockAccount(accountId: String, teamId: String, userId: String)
	case removeVaultMember(accountId: String, userId: String, vaultId: String)
	case replaceVaultKey(acceptedUnreadable: Int, accountId: String, vaultId: String)
	case confirmVaultKey(accountId: String, keyId: String, vaultId: String)
	case confirmVaultMembers(accountId: String, userIds: [String], vaultId: String)
	case listMyTeamInvitations(accountId: String)
	case acceptMyTeamInvitation(accountId: String, invitationId: String, linkToken: String?)
	case declineMyTeamInvitation(accountId: String, invitationId: String, linkToken: String?)
	case createTeamInvitation(accountId: String, email: String, role: TeamRole, teamId: String, vaults: [VaultAccess])
	case setTeamInvitationVaults(accountId: String, invitationId: String, teamId: String, vaults: [VaultAccess])
	case cancelTeamInvitation(accountId: String, invitationId: String, teamId: String)
	case resendTeamInvitation(accountId: String, invitationId: String, teamId: String)
	case readTeamPage(accountId: String)
	case readCurrentUser(accountId: String)
	case changeName(accountId: String, name: String)
	case checkEmergencyKit(accountId: String, lastCharacters: String)
	case makePassword(recipe: PasswordRecipe)
	case ratePassword(password: String)
	case writeEmergencyKit(kit: EmergencyKit)
	case readServerCode(text: String)
	case readEmergencyKit(text: String)
	case readServerRoutes(accountId: String)
	case inspectServerRoute(accountId: String, address: String)
	case changeServerRoute(accountId: String, address: String, remove: Bool)
	case readDeviceSessions(accountId: String)
	case renameDeviceSession(accountId: String, deviceName: String, sessionId: String)
	case revokeDeviceSession(accountId: String, sessionId: String)
	case readTeamMemberAccess(accountId: String, userId: String)
	case updateTeam(accountId: String, name: String, teamId: String)
	case updateVaultMemberRole(accountId: String, role: VaultRole, userId: String, vaultId: String)
	case setTeamImage(accountId: String, image: String, teamId: String)
	case removeTeamImage(accountId: String, teamId: String)
	case setVaultImage(accountId: String, image: String, vaultId: String)
	case removeVaultImage(accountId: String, vaultId: String)
	case convertVaultType(accountId: String, vaultId: String, vaultType: CreateVaultType)
	case disableTravelMode(accountId: String, masterPassword: String)
	case enableTravelMode(accountId: String, stayingVaultIds: [String])
	case inspectLocalData
	case resetLocalData
	case saveUnsavedChange(accountId: String, operationId: String, vaultId: String)
	case dismissUnsavedChange(accountId: String, operationId: String)
	case saveNewerItems(accountId: String, vaultId: String? = nil)
	case chooseVersion(accountId: String, guard: ItemEditGuard, keep: VersionToKeep, operationId: String)
	case suggestVaultIcon(name: String)
	case confirmServerKey(address: String)
	case findServer(address: String, insecureTransportConfirmed: Bool)
	case readSecretKeyHint(email: String, insecureTransportConfirmed: Bool, serverUrl: String)
	case signIn(email: String, insecureTransportConfirmed: Bool, masterPassword: String, secretKey: String, serverUrl: String)
	case sendRecoveryCode(email: String, insecureTransportConfirmed: Bool, serverUrl: String)
	case verifyRecovery(code: String, email: String, insecureTransportConfirmed: Bool, serverUrl: String)
	case prepareRecovery(recoveryKey: String)
	case recoverAccount(newMasterPassword: String)
	case discardAccountSetup
	case prepareAccountKey(accountId: String, currentMasterPassword: String, kind: AccountKeyKind)
	case prepareEmailChange(accountId: String, currentMasterPassword: String, newEmail: String)
	case changeCredentials(accountId: String, change: CredentialChange, currentMasterPassword: String)
	case biometricAvailability(accountIds: [String])
	case setBiometricEnabled(accountId: String, enabled: Bool)
	case biometricUnlockAccounts(accountIds: [String], promptMessage: String)
	case setMasterPasswordReentryPeriod(periodMs: String)
	case localSecuritySettings(accountId: String)
	case setInactivityTimeout(accountId: String, timeoutMs: String)
	case recordActivity(accountId: String)
	case recheckDevice
	case appLeft(awaitsAnswer: Bool)
	case networkReturned
	case setLanguage(language: WordLanguage)
	case quickUnlockAccounts(accountIds: [String], masterPassword: String)
	case quickUnlock(accountId: String, masterPassword: String)
	case lock(accountId: String)
	case removeAccount(accountId: String)
	case deleteAccount(accountId: String, confirmEmail: String, masterPassword: String)
	case deleteVault(accountId: String, items: Int, trashed: Int, vaultId: String)
	case updateVault(accountId: String, color: VaultColor? = nil, icon: VaultTextPatch, name: String?, shortForm: VaultTextPatch? = nil, vaultId: String)
	case createVault(accountId: String, color: VaultColor? = nil, icon: String, name: String, shortForm: String? = nil, vaultType: CreateVaultType)
	case createItem(accountId: String, draft: EditableItemDraft, vaultId: String)
	case updateItem(accountId: String, draft: EditableItemDraft, guard: ItemEditGuard, itemId: String, removedPasskeys: [String] = [], targetVaultId: String? = nil)
	case keepDraft(accountId: String, content: String, place: DraftPlace, vaultId: String)
	case readDraft(accountId: String)
	case dropDraft(accountId: String)
	case countVaultItems(accountId: String, vaultId: String)
	case checkItemDraft(accountId: String, draft: EditableItemDraft, guard: ItemEditGuard)
	case findLogins(address: String)
	case fillIn(accountId: String, address: String, isForeign: Bool, itemId: String, place: String?, wanted: [PageValue])
	case setLoginAddress(accountId: String, address: String, belongs: Bool, itemId: String)
	case setLoginPassword(accountId: String, itemId: String, password: String)
	case findPhonePasskeys(allowed: [String], caller: PasskeyCaller, rpId: String?)
	case findPhonePasskeyPlaces(caller: PasskeyCaller, rpId: String?, userName: String)
	case usePhonePasskey(accountId: String, passkey: PhonePasskeyUse)
	case createPhonePasskey(accountId: String, passkey: NewPhonePasskey)
	case duplicateItem(accountId: String, sourceGuard: ItemDuplicateGuard, sourceItemId: String, title: String)
	case setItemFavorite(accountId: String, favorite: Bool, itemId: String)
	case searchItems(accountId: String, query: String, vaultId: String?)
	case suggestItemValues(accountId: String, vaultId: String, written: WrittenLine?)
	case countTwins(accountId: String, category: ItemCategory, title: String, vaultId: String)
	case countPasswordsSeen(accountId: String, vaultIds: [String])
	case readTotpLink(link: String)
	case readItemValue(accountId: String, itemId: String, step: ItemStep)
	case noteItemUsed(accountId: String, itemId: String)
	case noteVaultOpened(accountId: String, vaultId: String)
	case noteMadePassword(accountId: String, address: String?, password: String, waitsFor: String?)
	case readMadePasswords(accountId: String)
	case readLoginSuggestions(accountId: String)
	case setWebsiteIcons(accountId: String, isOn: Bool)
	case setLeakCheck(accountId: String, isOn: Bool)
	case notePasswordHandled(accountId: String, isHandled: Bool, itemId: String)
	case trashItem(accountId: String, itemId: String)
	case restoreItem(accountId: String, itemId: String)
	case moveItem(accountId: String, itemId: String, targetVaultId: String)
	case moveItemToAccount(accountId: String, itemId: String, targetAccountId: String, targetVaultId: String)
	case permanentlyDeleteItem(accountId: String, itemId: String)
	case createShare(accountId: String, draft: CreateShareDraft, itemId: String)
	case listItemShareLinks(accountId: String, itemId: String)
	case listOwnShareLinks(accountId: String)
	case listShareAccessLogs(accountId: String, itemId: String, linkId: String)
	case revokeShareLink(accountId: String, itemId: String, linkId: String)
	case renameAttachment(accountId: String, attachmentId: String, name: String, vaultId: String? = nil)
	case deleteAttachment(accountId: String, attachmentId: String, vaultId: String? = nil)
	case itemTotp(accountId: String, itemId: String)
	case downloadAttachment(accountId: String, attachmentId: String)
	case uploadAttachment(accountId: String, contentType: String, fileSize: String, importFile: ImportUpload? = nil, itemId: String, name: String, vaultId: String? = nil)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .giveAccess(accountId, userIds, vaults):
			try fields.encode("giveAccess", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userIds, forKey: .userIds)
			try fields.encode(vaults, forKey: .vaults)
		case let .dismissWaitingVault(accountId, userId, vaultId):
			try fields.encode("dismissWaitingVault", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userId, forKey: .userId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .hideFormerMember(accountId, userId):
			try fields.encode("hideFormerMember", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userId, forKey: .userId)
		case let .readKeyWords(accountId, userId):
			try fields.encode("readKeyWords", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userId, forKey: .userId)
		case let .updateTeamMemberRole(accountId, role, teamId, userId):
			try fields.encode("updateTeamMemberRole", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(role, forKey: .role)
			try fields.encode(teamId, forKey: .teamId)
			try fields.encode(userId, forKey: .userId)
		case let .leaveTeam(accountId, teamId):
			try fields.encode("leaveTeam", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(teamId, forKey: .teamId)
		case let .removeTeamMember(accountId, lockAccount, teamId, userId):
			try fields.encode("removeTeamMember", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(lockAccount, forKey: .lockAccount)
			try fields.encode(teamId, forKey: .teamId)
			try fields.encode(userId, forKey: .userId)
		case let .unlockAccount(accountId, teamId, userId):
			try fields.encode("unlockAccount", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(teamId, forKey: .teamId)
			try fields.encode(userId, forKey: .userId)
		case let .removeVaultMember(accountId, userId, vaultId):
			try fields.encode("removeVaultMember", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userId, forKey: .userId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .replaceVaultKey(acceptedUnreadable, accountId, vaultId):
			try fields.encode("replaceVaultKey", forKey: .type)
			try fields.encode(acceptedUnreadable, forKey: .acceptedUnreadable)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .confirmVaultKey(accountId, keyId, vaultId):
			try fields.encode("confirmVaultKey", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(keyId, forKey: .keyId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .confirmVaultMembers(accountId, userIds, vaultId):
			try fields.encode("confirmVaultMembers", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userIds, forKey: .userIds)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .listMyTeamInvitations(accountId):
			try fields.encode("listMyTeamInvitations", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .acceptMyTeamInvitation(accountId, invitationId, linkToken):
			try fields.encode("acceptMyTeamInvitation", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(invitationId, forKey: .invitationId)
			try fields.encode(linkToken, forKey: .linkToken)
		case let .declineMyTeamInvitation(accountId, invitationId, linkToken):
			try fields.encode("declineMyTeamInvitation", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(invitationId, forKey: .invitationId)
			try fields.encode(linkToken, forKey: .linkToken)
		case let .createTeamInvitation(accountId, email, role, teamId, vaults):
			try fields.encode("createTeamInvitation", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(email, forKey: .email)
			try fields.encode(role, forKey: .role)
			try fields.encode(teamId, forKey: .teamId)
			try fields.encode(vaults, forKey: .vaults)
		case let .setTeamInvitationVaults(accountId, invitationId, teamId, vaults):
			try fields.encode("setTeamInvitationVaults", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(invitationId, forKey: .invitationId)
			try fields.encode(teamId, forKey: .teamId)
			try fields.encode(vaults, forKey: .vaults)
		case let .cancelTeamInvitation(accountId, invitationId, teamId):
			try fields.encode("cancelTeamInvitation", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(invitationId, forKey: .invitationId)
			try fields.encode(teamId, forKey: .teamId)
		case let .resendTeamInvitation(accountId, invitationId, teamId):
			try fields.encode("resendTeamInvitation", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(invitationId, forKey: .invitationId)
			try fields.encode(teamId, forKey: .teamId)
		case let .readTeamPage(accountId):
			try fields.encode("readTeamPage", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .readCurrentUser(accountId):
			try fields.encode("readCurrentUser", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .changeName(accountId, name):
			try fields.encode("changeName", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(name, forKey: .name)
		case let .checkEmergencyKit(accountId, lastCharacters):
			try fields.encode("checkEmergencyKit", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(lastCharacters, forKey: .lastCharacters)
		case let .makePassword(recipe):
			try fields.encode("makePassword", forKey: .type)
			try fields.encode(recipe, forKey: .recipe)
		case let .ratePassword(password):
			try fields.encode("ratePassword", forKey: .type)
			try fields.encode(password, forKey: .password)
		case let .writeEmergencyKit(kit):
			try fields.encode("writeEmergencyKit", forKey: .type)
			try fields.encode(kit, forKey: .kit)
		case let .readServerCode(text):
			try fields.encode("readServerCode", forKey: .type)
			try fields.encode(text, forKey: .text)
		case let .readEmergencyKit(text):
			try fields.encode("readEmergencyKit", forKey: .type)
			try fields.encode(text, forKey: .text)
		case let .readServerRoutes(accountId):
			try fields.encode("readServerRoutes", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .inspectServerRoute(accountId, address):
			try fields.encode("inspectServerRoute", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(address, forKey: .address)
		case let .changeServerRoute(accountId, address, remove):
			try fields.encode("changeServerRoute", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(address, forKey: .address)
			try fields.encode(remove, forKey: .remove)
		case let .readDeviceSessions(accountId):
			try fields.encode("readDeviceSessions", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .renameDeviceSession(accountId, deviceName, sessionId):
			try fields.encode("renameDeviceSession", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(deviceName, forKey: .deviceName)
			try fields.encode(sessionId, forKey: .sessionId)
		case let .revokeDeviceSession(accountId, sessionId):
			try fields.encode("revokeDeviceSession", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(sessionId, forKey: .sessionId)
		case let .readTeamMemberAccess(accountId, userId):
			try fields.encode("readTeamMemberAccess", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(userId, forKey: .userId)
		case let .updateTeam(accountId, name, teamId):
			try fields.encode("updateTeam", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(name, forKey: .name)
			try fields.encode(teamId, forKey: .teamId)
		case let .updateVaultMemberRole(accountId, role, userId, vaultId):
			try fields.encode("updateVaultMemberRole", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(role, forKey: .role)
			try fields.encode(userId, forKey: .userId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .setTeamImage(accountId, image, teamId):
			try fields.encode("setTeamImage", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(image, forKey: .image)
			try fields.encode(teamId, forKey: .teamId)
		case let .removeTeamImage(accountId, teamId):
			try fields.encode("removeTeamImage", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(teamId, forKey: .teamId)
		case let .setVaultImage(accountId, image, vaultId):
			try fields.encode("setVaultImage", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(image, forKey: .image)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .removeVaultImage(accountId, vaultId):
			try fields.encode("removeVaultImage", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .convertVaultType(accountId, vaultId, vaultType):
			try fields.encode("convertVaultType", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultId, forKey: .vaultId)
			try fields.encode(vaultType, forKey: .vaultType)
		case let .disableTravelMode(accountId, masterPassword):
			try fields.encode("disableTravelMode", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(masterPassword, forKey: .masterPassword)
		case let .enableTravelMode(accountId, stayingVaultIds):
			try fields.encode("enableTravelMode", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(stayingVaultIds, forKey: .stayingVaultIds)
		case .inspectLocalData:
			try fields.encode("inspectLocalData", forKey: .type)
		case .resetLocalData:
			try fields.encode("resetLocalData", forKey: .type)
		case let .saveUnsavedChange(accountId, operationId, vaultId):
			try fields.encode("saveUnsavedChange", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(operationId, forKey: .operationId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .dismissUnsavedChange(accountId, operationId):
			try fields.encode("dismissUnsavedChange", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(operationId, forKey: .operationId)
		case let .saveNewerItems(accountId, vaultId):
			try fields.encode("saveNewerItems", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encodeIfPresent(vaultId, forKey: .vaultId)
		case let .chooseVersion(accountId, `guard`, keep, operationId):
			try fields.encode("chooseVersion", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(`guard`, forKey: .`guard`)
			try fields.encode(keep, forKey: .keep)
			try fields.encode(operationId, forKey: .operationId)
		case let .suggestVaultIcon(name):
			try fields.encode("suggestVaultIcon", forKey: .type)
			try fields.encode(name, forKey: .name)
		case let .confirmServerKey(address):
			try fields.encode("confirmServerKey", forKey: .type)
			try fields.encode(address, forKey: .address)
		case let .findServer(address, insecureTransportConfirmed):
			try fields.encode("findServer", forKey: .type)
			try fields.encode(address, forKey: .address)
			try fields.encode(insecureTransportConfirmed, forKey: .insecureTransportConfirmed)
		case let .readSecretKeyHint(email, insecureTransportConfirmed, serverUrl):
			try fields.encode("readSecretKeyHint", forKey: .type)
			try fields.encode(email, forKey: .email)
			try fields.encode(insecureTransportConfirmed, forKey: .insecureTransportConfirmed)
			try fields.encode(serverUrl, forKey: .serverUrl)
		case let .signIn(email, insecureTransportConfirmed, masterPassword, secretKey, serverUrl):
			try fields.encode("signIn", forKey: .type)
			try fields.encode(email, forKey: .email)
			try fields.encode(insecureTransportConfirmed, forKey: .insecureTransportConfirmed)
			try fields.encode(masterPassword, forKey: .masterPassword)
			try fields.encode(secretKey, forKey: .secretKey)
			try fields.encode(serverUrl, forKey: .serverUrl)
		case let .sendRecoveryCode(email, insecureTransportConfirmed, serverUrl):
			try fields.encode("sendRecoveryCode", forKey: .type)
			try fields.encode(email, forKey: .email)
			try fields.encode(insecureTransportConfirmed, forKey: .insecureTransportConfirmed)
			try fields.encode(serverUrl, forKey: .serverUrl)
		case let .verifyRecovery(code, email, insecureTransportConfirmed, serverUrl):
			try fields.encode("verifyRecovery", forKey: .type)
			try fields.encode(code, forKey: .code)
			try fields.encode(email, forKey: .email)
			try fields.encode(insecureTransportConfirmed, forKey: .insecureTransportConfirmed)
			try fields.encode(serverUrl, forKey: .serverUrl)
		case let .prepareRecovery(recoveryKey):
			try fields.encode("prepareRecovery", forKey: .type)
			try fields.encode(recoveryKey, forKey: .recoveryKey)
		case let .recoverAccount(newMasterPassword):
			try fields.encode("recoverAccount", forKey: .type)
			try fields.encode(newMasterPassword, forKey: .newMasterPassword)
		case .discardAccountSetup:
			try fields.encode("discardAccountSetup", forKey: .type)
		case let .prepareAccountKey(accountId, currentMasterPassword, kind):
			try fields.encode("prepareAccountKey", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(currentMasterPassword, forKey: .currentMasterPassword)
			try fields.encode(kind, forKey: .kind)
		case let .prepareEmailChange(accountId, currentMasterPassword, newEmail):
			try fields.encode("prepareEmailChange", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(currentMasterPassword, forKey: .currentMasterPassword)
			try fields.encode(newEmail, forKey: .newEmail)
		case let .changeCredentials(accountId, change, currentMasterPassword):
			try fields.encode("changeCredentials", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(change, forKey: .change)
			try fields.encode(currentMasterPassword, forKey: .currentMasterPassword)
		case let .biometricAvailability(accountIds):
			try fields.encode("biometricAvailability", forKey: .type)
			try fields.encode(accountIds, forKey: .accountIds)
		case let .setBiometricEnabled(accountId, enabled):
			try fields.encode("setBiometricEnabled", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(enabled, forKey: .enabled)
		case let .biometricUnlockAccounts(accountIds, promptMessage):
			try fields.encode("biometricUnlockAccounts", forKey: .type)
			try fields.encode(accountIds, forKey: .accountIds)
			try fields.encode(promptMessage, forKey: .promptMessage)
		case let .setMasterPasswordReentryPeriod(periodMs):
			try fields.encode("setMasterPasswordReentryPeriod", forKey: .type)
			try fields.encode(periodMs, forKey: .periodMs)
		case let .localSecuritySettings(accountId):
			try fields.encode("localSecuritySettings", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .setInactivityTimeout(accountId, timeoutMs):
			try fields.encode("setInactivityTimeout", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(timeoutMs, forKey: .timeoutMs)
		case let .recordActivity(accountId):
			try fields.encode("recordActivity", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case .recheckDevice:
			try fields.encode("recheckDevice", forKey: .type)
		case let .appLeft(awaitsAnswer):
			try fields.encode("appLeft", forKey: .type)
			try fields.encode(awaitsAnswer, forKey: .awaitsAnswer)
		case .networkReturned:
			try fields.encode("networkReturned", forKey: .type)
		case let .setLanguage(language):
			try fields.encode("setLanguage", forKey: .type)
			try fields.encode(language, forKey: .language)
		case let .quickUnlockAccounts(accountIds, masterPassword):
			try fields.encode("quickUnlockAccounts", forKey: .type)
			try fields.encode(accountIds, forKey: .accountIds)
			try fields.encode(masterPassword, forKey: .masterPassword)
		case let .quickUnlock(accountId, masterPassword):
			try fields.encode("quickUnlock", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(masterPassword, forKey: .masterPassword)
		case let .lock(accountId):
			try fields.encode("lock", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .removeAccount(accountId):
			try fields.encode("removeAccount", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .deleteAccount(accountId, confirmEmail, masterPassword):
			try fields.encode("deleteAccount", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(confirmEmail, forKey: .confirmEmail)
			try fields.encode(masterPassword, forKey: .masterPassword)
		case let .deleteVault(accountId, items, trashed, vaultId):
			try fields.encode("deleteVault", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(items, forKey: .items)
			try fields.encode(trashed, forKey: .trashed)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .updateVault(accountId, color, icon, name, shortForm, vaultId):
			try fields.encode("updateVault", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encodeIfPresent(color, forKey: .color)
			try fields.encode(icon, forKey: .icon)
			try fields.encode(name, forKey: .name)
			try fields.encodeIfPresent(shortForm, forKey: .shortForm)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .createVault(accountId, color, icon, name, shortForm, vaultType):
			try fields.encode("createVault", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encodeIfPresent(color, forKey: .color)
			try fields.encode(icon, forKey: .icon)
			try fields.encode(name, forKey: .name)
			try fields.encodeIfPresent(shortForm, forKey: .shortForm)
			try fields.encode(vaultType, forKey: .vaultType)
		case let .createItem(accountId, draft, vaultId):
			try fields.encode("createItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(draft, forKey: .draft)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .updateItem(accountId, draft, `guard`, itemId, removedPasskeys, targetVaultId):
			try fields.encode("updateItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(draft, forKey: .draft)
			try fields.encode(`guard`, forKey: .`guard`)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(removedPasskeys, forKey: .removedPasskeys)
			try fields.encodeIfPresent(targetVaultId, forKey: .targetVaultId)
		case let .keepDraft(accountId, content, place, vaultId):
			try fields.encode("keepDraft", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(content, forKey: .content)
			try fields.encode(place, forKey: .place)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .readDraft(accountId):
			try fields.encode("readDraft", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .dropDraft(accountId):
			try fields.encode("dropDraft", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .countVaultItems(accountId, vaultId):
			try fields.encode("countVaultItems", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .checkItemDraft(accountId, draft, `guard`):
			try fields.encode("checkItemDraft", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(draft, forKey: .draft)
			try fields.encode(`guard`, forKey: .`guard`)
		case let .findLogins(address):
			try fields.encode("findLogins", forKey: .type)
			try fields.encode(address, forKey: .address)
		case let .fillIn(accountId, address, isForeign, itemId, place, wanted):
			try fields.encode("fillIn", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(address, forKey: .address)
			try fields.encode(isForeign, forKey: .isForeign)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(place, forKey: .place)
			try fields.encode(wanted, forKey: .wanted)
		case let .setLoginAddress(accountId, address, belongs, itemId):
			try fields.encode("setLoginAddress", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(address, forKey: .address)
			try fields.encode(belongs, forKey: .belongs)
			try fields.encode(itemId, forKey: .itemId)
		case let .setLoginPassword(accountId, itemId, password):
			try fields.encode("setLoginPassword", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(password, forKey: .password)
		case let .findPhonePasskeys(allowed, caller, rpId):
			try fields.encode("findPhonePasskeys", forKey: .type)
			try fields.encode(allowed, forKey: .allowed)
			try fields.encode(caller, forKey: .caller)
			try fields.encode(rpId, forKey: .rpId)
		case let .findPhonePasskeyPlaces(caller, rpId, userName):
			try fields.encode("findPhonePasskeyPlaces", forKey: .type)
			try fields.encode(caller, forKey: .caller)
			try fields.encode(rpId, forKey: .rpId)
			try fields.encode(userName, forKey: .userName)
		case let .usePhonePasskey(accountId, passkey):
			try fields.encode("usePhonePasskey", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(passkey, forKey: .passkey)
		case let .createPhonePasskey(accountId, passkey):
			try fields.encode("createPhonePasskey", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(passkey, forKey: .passkey)
		case let .duplicateItem(accountId, sourceGuard, sourceItemId, title):
			try fields.encode("duplicateItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(sourceGuard, forKey: .sourceGuard)
			try fields.encode(sourceItemId, forKey: .sourceItemId)
			try fields.encode(title, forKey: .title)
		case let .setItemFavorite(accountId, favorite, itemId):
			try fields.encode("setItemFavorite", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(favorite, forKey: .favorite)
			try fields.encode(itemId, forKey: .itemId)
		case let .searchItems(accountId, query, vaultId):
			try fields.encode("searchItems", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(query, forKey: .query)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .suggestItemValues(accountId, vaultId, written):
			try fields.encode("suggestItemValues", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultId, forKey: .vaultId)
			try fields.encode(written, forKey: .written)
		case let .countTwins(accountId, category, title, vaultId):
			try fields.encode("countTwins", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(category, forKey: .category)
			try fields.encode(title, forKey: .title)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .countPasswordsSeen(accountId, vaultIds):
			try fields.encode("countPasswordsSeen", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultIds, forKey: .vaultIds)
		case let .readTotpLink(link):
			try fields.encode("readTotpLink", forKey: .type)
			try fields.encode(link, forKey: .link)
		case let .readItemValue(accountId, itemId, step):
			try fields.encode("readItemValue", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(step, forKey: .step)
		case let .noteItemUsed(accountId, itemId):
			try fields.encode("noteItemUsed", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .noteVaultOpened(accountId, vaultId):
			try fields.encode("noteVaultOpened", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .noteMadePassword(accountId, address, password, waitsFor):
			try fields.encode("noteMadePassword", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(address, forKey: .address)
			try fields.encode(password, forKey: .password)
			try fields.encode(waitsFor, forKey: .waitsFor)
		case let .readMadePasswords(accountId):
			try fields.encode("readMadePasswords", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .readLoginSuggestions(accountId):
			try fields.encode("readLoginSuggestions", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .setWebsiteIcons(accountId, isOn):
			try fields.encode("setWebsiteIcons", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(isOn, forKey: .isOn)
		case let .setLeakCheck(accountId, isOn):
			try fields.encode("setLeakCheck", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(isOn, forKey: .isOn)
		case let .notePasswordHandled(accountId, isHandled, itemId):
			try fields.encode("notePasswordHandled", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(isHandled, forKey: .isHandled)
			try fields.encode(itemId, forKey: .itemId)
		case let .trashItem(accountId, itemId):
			try fields.encode("trashItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .restoreItem(accountId, itemId):
			try fields.encode("restoreItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .moveItem(accountId, itemId, targetVaultId):
			try fields.encode("moveItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(targetVaultId, forKey: .targetVaultId)
		case let .moveItemToAccount(accountId, itemId, targetAccountId, targetVaultId):
			try fields.encode("moveItemToAccount", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(targetAccountId, forKey: .targetAccountId)
			try fields.encode(targetVaultId, forKey: .targetVaultId)
		case let .permanentlyDeleteItem(accountId, itemId):
			try fields.encode("permanentlyDeleteItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .createShare(accountId, draft, itemId):
			try fields.encode("createShare", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(draft, forKey: .draft)
			try fields.encode(itemId, forKey: .itemId)
		case let .listItemShareLinks(accountId, itemId):
			try fields.encode("listItemShareLinks", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .listOwnShareLinks(accountId):
			try fields.encode("listOwnShareLinks", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
		case let .listShareAccessLogs(accountId, itemId, linkId):
			try fields.encode("listShareAccessLogs", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(linkId, forKey: .linkId)
		case let .revokeShareLink(accountId, itemId, linkId):
			try fields.encode("revokeShareLink", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(linkId, forKey: .linkId)
		case let .renameAttachment(accountId, attachmentId, name, vaultId):
			try fields.encode("renameAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(attachmentId, forKey: .attachmentId)
			try fields.encode(name, forKey: .name)
			try fields.encodeIfPresent(vaultId, forKey: .vaultId)
		case let .deleteAttachment(accountId, attachmentId, vaultId):
			try fields.encode("deleteAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(attachmentId, forKey: .attachmentId)
			try fields.encodeIfPresent(vaultId, forKey: .vaultId)
		case let .itemTotp(accountId, itemId):
			try fields.encode("itemTotp", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .downloadAttachment(accountId, attachmentId):
			try fields.encode("downloadAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(attachmentId, forKey: .attachmentId)
		case let .uploadAttachment(accountId, contentType, fileSize, importFile, itemId, name, vaultId):
			try fields.encode("uploadAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(contentType, forKey: .contentType)
			try fields.encode(fileSize, forKey: .fileSize)
			try fields.encodeIfPresent(importFile, forKey: .importFile)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(name, forKey: .name)
			try fields.encodeIfPresent(vaultId, forKey: .vaultId)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case `guard`, acceptedUnreadable, accountId, accountIds, address, allowed, attachmentId, awaitsAnswer, belongs, caller, category, change, code, color, confirmEmail, content, contentType, currentMasterPassword, deviceName, draft, email, enabled, favorite, fileSize, icon, image, importFile, insecureTransportConfirmed, invitationId, isForeign, isHandled, isOn, itemId, items, keep, keyId, kind, kit, language, lastCharacters, link, linkId, linkToken, lockAccount, masterPassword, name, newEmail, newMasterPassword, operationId, passkey, password, periodMs, place, promptMessage, query, recipe, recoveryKey, remove, removedPasskeys, role, rpId, secretKey, serverUrl, sessionId, shortForm, sourceGuard, sourceItemId, stayingVaultIds, step, targetAccountId, targetVaultId, teamId, text, timeoutMs, title, trashed, type, userId, userIds, userName, vaultId, vaultIds, vaultType, vaults, waitsFor, wanted, written
	}
}

enum RuntimeResponse: Decodable, Hashable, Sendable, Unprinted {
	case accessGiven(results: [GivenAccess])
	case formerMemberHidden(userId: String)
	case accountUnlocked(userId: String)
	case waitingVaultDismissed(userId: String, vaultId: String)
	case keyWordsRead(words: KeyWords)
	case teamMemberRoleUpdated(role: TeamRole, teamId: String, userId: String)
	case teamLeft(teamId: String)
	case memberRemoved(membersChanged: Bool, vaultIdsDue: [String], vaultsDueForOthers: Int)
	case vaultKeyReplaced(vaultId: String)
	case vaultKeyConfirmed(accountId: String, vaultId: String)
	case vaultMembersConfirmed(accountId: String, vaultId: String)
	case vaultKeyLeavesUnreadable(count: Int, vaultId: String)
	case myTeamInvitations(invitations: [MyTeamInvitation])
	case myTeamInvitationAccepted(teamId: String, teamName: String)
	case myTeamInvitationAcceptRefreshRequired(teamId: String, teamName: String)
	case myTeamInvitationDeclined
	case myTeamInvitationUncertain(action: MyInvitationAction, currentTeamId: String?, invitationId: String, pending: Bool?)
	case teamInvitationCreated(invitationId: String, link: String)
	case teamInvitationVaultsSet(invitationId: String)
	case teamInvitationUncertain
	case teamInvitationCancelled(invitationId: String)
	case teamInvitationResent(invitationId: String, link: String)
	case teamInvitationAdminUncertain(action: InvitationAdminAction, invitationId: String, pending: Bool?)
	case teamPage(page: TeamPageData)
	case currentUser(user: CurrentUserData)
	case nameChanged
	case emergencyKitChecked(isRight: Bool)
	case passwordMade(made: NewPassword)
	case passwordRated(strength: NewPasswordStrength)
	case itemTotp(code: String)
	case itemMovedToAccount(accountId: String, itemId: String)
	case emergencyKitWritten(text: String)
	case serverCodeRead(address: String?)
	case emergencyKitRead(kit: EmergencyKit?)
	case serverRouteHost(host: String)
	case serverRoutes(origins: [String]?)
	case deviceSessions(sessions: [DeviceSession])
	case deviceSessionRenamed(deviceName: String, sessionId: String)
	case deviceSessionRevoked(sessionId: String)
	case currentDeviceSessionRevokeRefused(sessionId: String)
	case teamMemberAccess(access: TeamMemberAccess)
	case teamUpdated(teamId: String)
	case vaultChanged(vaultId: String)
	case vaultMemberRoleUpdated(role: VaultRole, userId: String, vaultId: String)
	case travelMode(accountId: String, result: TravelModeCommandResult)
	case activityRecorded
	case appLeft(locksInMs: Int? = nil)
	case networkReturnNoted
	case languageSet
	case deviceRechecked(restartRequired: Bool)
	case localSecuritySettings(accountId: String, inactivityTimeoutMs: String, masterPasswordReentryPeriodMs: String)
	case accountsUnlocked(accounts: [AccountUnlockResult])
	case biometricAvailability(accounts: [BiometricAccountAvailability], hardware: BiometricHardware, masterPasswordReentryPeriodMs: String)
	case biometricEnabled(accountId: String, enabled: Bool)
	case biometricUnlock(accounts: [BiometricAccountUnlock])
	case masterPasswordReentryPeriod(periodMs: String)
	case localData(accounts: [LocalDataAccount])
	case localDataReset
	case versionChosen(itemId: String)
	case unsavedChangeDismissed(accountId: String, operationId: String)
	case newerItemsSaved(left: Int, saved: Int)
	case serverSearched(answer: ServerSearch)
	case secretKeyHintRead(hint: String?)
	case signedIn(accountId: String, userId: String)
	case recoveryBegun(codeRequired: Bool)
	case recoveryCodeChecked(accepted: Bool)
	case recoveryKeyRejected
	case recoveryPrepared(kit: EmergencyKit)
	case accountRecovered(accountId: String?)
	case accountSetupDiscarded
	case accountKeyPrepared(key: String, kit: EmergencyKit)
	case emailChangePrepared(codeRequired: Bool)
	case credentialsChanged(unlocked: Bool)
	case accessChanged(access: AccountAccessState, accountId: String)
	case accountDeletion(outcome: AccountDeletionOutcome)
	case vaultDeletionAccepted(operationId: String, replicaRevision: String, vaultId: String)
	case vaultUpdateAccepted(operationId: String, replicaRevision: String, vaultId: String)
	case vaultCreationAccepted(operationId: String, replicaRevision: String, vaultId: String)
	case accepted(itemId: String, operationId: String, replicaRevision: String)
	case itemEditNotSaved(operationId: String, rejectionCode: String)
	case itemDraftRefused(field: ItemDraftField)
	case itemDraftFits
	case importBatchAccepted(itemIds: [String], operationId: String, replicaRevision: String, vaultId: String)
	case shareLinkCreated(accountId: String, itemId: String, link: CreatedShareLink)
	case shareLinkRefused(reason: ShareRefusal)
	case itemShareLinks(accountId: String, baseShareUrl: String, itemId: String, links: [ShareLinkSummary])
	case noted
	case madePasswords(passwords: [MadePassword])
	case loginSuggestions(suggestions: [LoginSuggestion])
	case filledIn(hasMore: Bool, values: [FilledValue])
	case itemsFound(found: ItemSearchResult)
	case itemValueRead(String)
	case itemValuesSuggested(suggestions: ItemSuggestions)
	case vaultIconSuggested(icon: String)
	case passwordsSeenCounted(count: Int)
	case draftRead(draft: FormDraft?)
	case vaultItemsCounted(items: Int, trashed: Int)
	case twinsCounted(count: Int)
	case totpLinkRead(setup: TotpSetup?)
	case loginsFound(logins: LoginsForPage)
	case passkeyChoices(choices: [PasskeyChoice])
	case personRequired
	case passkeyUsed(assertion: PasskeyAssertion)
	case passkeyCreated(created: CreatedPasskey)
	case passkeyExists
	case ownShareLinks(links: [OwnShareLink])
	case shareAccessLogs(accountId: String, linkId: String, logs: [ShareAccessLog])
	case shareLinkRevoked(accountId: String, linkId: String)
	case attachmentRenamed(accountId: String, attachmentId: String)
	case attachmentDeleted(accountId: String, attachmentId: String)
	case attachmentDownloaded(accountId: String, attachmentId: String)
	case attachmentUploaded(attachmentId: String, replicaRevision: String)
	case teardown(failures: [TeardownPhase] = [], scope: TeardownScope, status: TeardownStatus)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "accessGiven": self = try .accessGiven(results: fields.decode([GivenAccess].self, forKey: .results))
		case "formerMemberHidden": self = try .formerMemberHidden(userId: fields.decode(String.self, forKey: .userId))
		case "accountUnlocked": self = try .accountUnlocked(userId: fields.decode(String.self, forKey: .userId))
		case "waitingVaultDismissed": self = try .waitingVaultDismissed(userId: fields.decode(String.self, forKey: .userId), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "keyWordsRead": self = try .keyWordsRead(words: fields.decode(KeyWords.self, forKey: .words))
		case "teamMemberRoleUpdated": self = try .teamMemberRoleUpdated(role: fields.decode(TeamRole.self, forKey: .role), teamId: fields.decode(String.self, forKey: .teamId), userId: fields.decode(String.self, forKey: .userId))
		case "teamLeft": self = try .teamLeft(teamId: fields.decode(String.self, forKey: .teamId))
		case "memberRemoved": self = try .memberRemoved(membersChanged: fields.decode(Bool.self, forKey: .membersChanged), vaultIdsDue: fields.decode([String].self, forKey: .vaultIdsDue), vaultsDueForOthers: fields.decode(Int.self, forKey: .vaultsDueForOthers))
		case "vaultKeyReplaced": self = try .vaultKeyReplaced(vaultId: fields.decode(String.self, forKey: .vaultId))
		case "vaultKeyConfirmed": self = try .vaultKeyConfirmed(accountId: fields.decode(String.self, forKey: .accountId), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "vaultMembersConfirmed": self = try .vaultMembersConfirmed(accountId: fields.decode(String.self, forKey: .accountId), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "vaultKeyLeavesUnreadable": self = try .vaultKeyLeavesUnreadable(count: fields.decode(Int.self, forKey: .count), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "myTeamInvitations": self = try .myTeamInvitations(invitations: fields.decode([MyTeamInvitation].self, forKey: .invitations))
		case "myTeamInvitationAccepted": self = try .myTeamInvitationAccepted(teamId: fields.decode(String.self, forKey: .teamId), teamName: fields.decode(String.self, forKey: .teamName))
		case "myTeamInvitationAcceptRefreshRequired": self = try .myTeamInvitationAcceptRefreshRequired(teamId: fields.decode(String.self, forKey: .teamId), teamName: fields.decode(String.self, forKey: .teamName))
		case "myTeamInvitationDeclined": self = .myTeamInvitationDeclined
		case "myTeamInvitationUncertain": self = try .myTeamInvitationUncertain(action: fields.decode(MyInvitationAction.self, forKey: .action), currentTeamId: fields.decodeIfPresent(String.self, forKey: .currentTeamId), invitationId: fields.decode(String.self, forKey: .invitationId), pending: fields.decodeIfPresent(Bool.self, forKey: .pending))
		case "teamInvitationCreated": self = try .teamInvitationCreated(invitationId: fields.decode(String.self, forKey: .invitationId), link: fields.decode(String.self, forKey: .link))
		case "teamInvitationVaultsSet": self = try .teamInvitationVaultsSet(invitationId: fields.decode(String.self, forKey: .invitationId))
		case "teamInvitationUncertain": self = .teamInvitationUncertain
		case "teamInvitationCancelled": self = try .teamInvitationCancelled(invitationId: fields.decode(String.self, forKey: .invitationId))
		case "teamInvitationResent": self = try .teamInvitationResent(invitationId: fields.decode(String.self, forKey: .invitationId), link: fields.decode(String.self, forKey: .link))
		case "teamInvitationAdminUncertain": self = try .teamInvitationAdminUncertain(action: fields.decode(InvitationAdminAction.self, forKey: .action), invitationId: fields.decode(String.self, forKey: .invitationId), pending: fields.decodeIfPresent(Bool.self, forKey: .pending))
		case "teamPage": self = try .teamPage(page: fields.decode(TeamPageData.self, forKey: .page))
		case "currentUser": self = try .currentUser(user: fields.decode(CurrentUserData.self, forKey: .user))
		case "nameChanged": self = .nameChanged
		case "emergencyKitChecked": self = try .emergencyKitChecked(isRight: fields.decode(Bool.self, forKey: .isRight))
		case "passwordMade": self = try .passwordMade(made: fields.decode(NewPassword.self, forKey: .made))
		case "passwordRated": self = try .passwordRated(strength: fields.decode(NewPasswordStrength.self, forKey: .strength))
		case "itemTotp": self = try .itemTotp(code: fields.decode(String.self, forKey: .code))
		case "itemMovedToAccount": self = try .itemMovedToAccount(accountId: fields.decode(String.self, forKey: .accountId), itemId: fields.decode(String.self, forKey: .itemId))
		case "emergencyKitWritten": self = try .emergencyKitWritten(text: fields.decode(String.self, forKey: .text))
		case "serverCodeRead": self = try .serverCodeRead(address: fields.decodeIfPresent(String.self, forKey: .address))
		case "emergencyKitRead": self = try .emergencyKitRead(kit: fields.decodeIfPresent(EmergencyKit.self, forKey: .kit))
		case "serverRouteHost": self = try .serverRouteHost(host: fields.decode(String.self, forKey: .host))
		case "serverRoutes": self = try .serverRoutes(origins: fields.decodeIfPresent([String].self, forKey: .origins))
		case "deviceSessions": self = try .deviceSessions(sessions: fields.decode([DeviceSession].self, forKey: .sessions))
		case "deviceSessionRenamed": self = try .deviceSessionRenamed(deviceName: fields.decode(String.self, forKey: .deviceName), sessionId: fields.decode(String.self, forKey: .sessionId))
		case "deviceSessionRevoked": self = try .deviceSessionRevoked(sessionId: fields.decode(String.self, forKey: .sessionId))
		case "currentDeviceSessionRevokeRefused": self = try .currentDeviceSessionRevokeRefused(sessionId: fields.decode(String.self, forKey: .sessionId))
		case "teamMemberAccess": self = try .teamMemberAccess(access: fields.decode(TeamMemberAccess.self, forKey: .access))
		case "teamUpdated": self = try .teamUpdated(teamId: fields.decode(String.self, forKey: .teamId))
		case "vaultChanged": self = try .vaultChanged(vaultId: fields.decode(String.self, forKey: .vaultId))
		case "vaultMemberRoleUpdated": self = try .vaultMemberRoleUpdated(role: fields.decode(VaultRole.self, forKey: .role), userId: fields.decode(String.self, forKey: .userId), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "travelMode": self = try .travelMode(accountId: fields.decode(String.self, forKey: .accountId), result: fields.decode(TravelModeCommandResult.self, forKey: .result))
		case "activityRecorded": self = .activityRecorded
		case "appLeft": self = try .appLeft(locksInMs: fields.decodeIfPresent(Int.self, forKey: .locksInMs))
		case "networkReturnNoted": self = .networkReturnNoted
		case "languageSet": self = .languageSet
		case "deviceRechecked": self = try .deviceRechecked(restartRequired: fields.decode(Bool.self, forKey: .restartRequired))
		case "localSecuritySettings": self = try .localSecuritySettings(accountId: fields.decode(String.self, forKey: .accountId), inactivityTimeoutMs: fields.decode(String.self, forKey: .inactivityTimeoutMs), masterPasswordReentryPeriodMs: fields.decode(String.self, forKey: .masterPasswordReentryPeriodMs))
		case "accountsUnlocked": self = try .accountsUnlocked(accounts: fields.decode([AccountUnlockResult].self, forKey: .accounts))
		case "biometricAvailability": self = try .biometricAvailability(accounts: fields.decode([BiometricAccountAvailability].self, forKey: .accounts), hardware: fields.decode(BiometricHardware.self, forKey: .hardware), masterPasswordReentryPeriodMs: fields.decode(String.self, forKey: .masterPasswordReentryPeriodMs))
		case "biometricEnabled": self = try .biometricEnabled(accountId: fields.decode(String.self, forKey: .accountId), enabled: fields.decode(Bool.self, forKey: .enabled))
		case "biometricUnlock": self = try .biometricUnlock(accounts: fields.decode([BiometricAccountUnlock].self, forKey: .accounts))
		case "masterPasswordReentryPeriod": self = try .masterPasswordReentryPeriod(periodMs: fields.decode(String.self, forKey: .periodMs))
		case "localData": self = try .localData(accounts: fields.decode([LocalDataAccount].self, forKey: .accounts))
		case "localDataReset": self = .localDataReset
		case "versionChosen": self = try .versionChosen(itemId: fields.decode(String.self, forKey: .itemId))
		case "unsavedChangeDismissed": self = try .unsavedChangeDismissed(accountId: fields.decode(String.self, forKey: .accountId), operationId: fields.decode(String.self, forKey: .operationId))
		case "newerItemsSaved": self = try .newerItemsSaved(left: fields.decode(Int.self, forKey: .left), saved: fields.decode(Int.self, forKey: .saved))
		case "serverSearched": self = try .serverSearched(answer: fields.decode(ServerSearch.self, forKey: .answer))
		case "secretKeyHintRead": self = try .secretKeyHintRead(hint: fields.decodeIfPresent(String.self, forKey: .hint))
		case "signedIn": self = try .signedIn(accountId: fields.decode(String.self, forKey: .accountId), userId: fields.decode(String.self, forKey: .userId))
		case "recoveryBegun": self = try .recoveryBegun(codeRequired: fields.decode(Bool.self, forKey: .codeRequired))
		case "recoveryCodeChecked": self = try .recoveryCodeChecked(accepted: fields.decode(Bool.self, forKey: .accepted))
		case "recoveryKeyRejected": self = .recoveryKeyRejected
		case "recoveryPrepared": self = try .recoveryPrepared(kit: fields.decode(EmergencyKit.self, forKey: .kit))
		case "accountRecovered": self = try .accountRecovered(accountId: fields.decodeIfPresent(String.self, forKey: .accountId))
		case "accountSetupDiscarded": self = .accountSetupDiscarded
		case "accountKeyPrepared": self = try .accountKeyPrepared(key: fields.decode(String.self, forKey: .key), kit: fields.decode(EmergencyKit.self, forKey: .kit))
		case "emailChangePrepared": self = try .emailChangePrepared(codeRequired: fields.decode(Bool.self, forKey: .codeRequired))
		case "credentialsChanged": self = try .credentialsChanged(unlocked: fields.decode(Bool.self, forKey: .unlocked))
		case "accessChanged": self = try .accessChanged(access: fields.decode(AccountAccessState.self, forKey: .access), accountId: fields.decode(String.self, forKey: .accountId))
		case "accountDeletion": self = try .accountDeletion(outcome: fields.decode(AccountDeletionOutcome.self, forKey: .outcome))
		case "vaultDeletionAccepted": self = try .vaultDeletionAccepted(operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "vaultUpdateAccepted": self = try .vaultUpdateAccepted(operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "vaultCreationAccepted": self = try .vaultCreationAccepted(operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "accepted": self = try .accepted(itemId: fields.decode(String.self, forKey: .itemId), operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision))
		case "itemEditNotSaved": self = try .itemEditNotSaved(operationId: fields.decode(String.self, forKey: .operationId), rejectionCode: fields.decode(String.self, forKey: .rejectionCode))
		case "itemDraftRefused": self = try .itemDraftRefused(field: fields.decode(ItemDraftField.self, forKey: .field))
		case "itemDraftFits": self = .itemDraftFits
		case "importBatchAccepted": self = try .importBatchAccepted(itemIds: fields.decode([String].self, forKey: .itemIds), operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "shareLinkCreated": self = try .shareLinkCreated(accountId: fields.decode(String.self, forKey: .accountId), itemId: fields.decode(String.self, forKey: .itemId), link: fields.decode(CreatedShareLink.self, forKey: .link))
		case "shareLinkRefused": self = try .shareLinkRefused(reason: fields.decode(ShareRefusal.self, forKey: .reason))
		case "itemShareLinks": self = try .itemShareLinks(accountId: fields.decode(String.self, forKey: .accountId), baseShareUrl: fields.decode(String.self, forKey: .baseShareUrl), itemId: fields.decode(String.self, forKey: .itemId), links: fields.decode([ShareLinkSummary].self, forKey: .links))
		case "noted": self = .noted
		case "madePasswords": self = try .madePasswords(passwords: fields.decode([MadePassword].self, forKey: .passwords))
		case "loginSuggestions": self = try .loginSuggestions(suggestions: fields.decode([LoginSuggestion].self, forKey: .suggestions))
		case "filledIn": self = try .filledIn(hasMore: fields.decode(Bool.self, forKey: .hasMore), values: fields.decode([FilledValue].self, forKey: .values))
		case "itemsFound": self = try .itemsFound(found: fields.decode(ItemSearchResult.self, forKey: .found))
		case "itemValueRead": self = try .itemValueRead(fields.decode(String.self, forKey: .value))
		case "itemValuesSuggested": self = try .itemValuesSuggested(suggestions: fields.decode(ItemSuggestions.self, forKey: .suggestions))
		case "vaultIconSuggested": self = try .vaultIconSuggested(icon: fields.decode(String.self, forKey: .icon))
		case "passwordsSeenCounted": self = try .passwordsSeenCounted(count: fields.decode(Int.self, forKey: .count))
		case "draftRead": self = try .draftRead(draft: fields.decodeIfPresent(FormDraft.self, forKey: .draft))
		case "vaultItemsCounted": self = try .vaultItemsCounted(items: fields.decode(Int.self, forKey: .items), trashed: fields.decode(Int.self, forKey: .trashed))
		case "twinsCounted": self = try .twinsCounted(count: fields.decode(Int.self, forKey: .count))
		case "totpLinkRead": self = try .totpLinkRead(setup: fields.decodeIfPresent(TotpSetup.self, forKey: .setup))
		case "loginsFound": self = try .loginsFound(logins: fields.decode(LoginsForPage.self, forKey: .logins))
		case "passkeyChoices": self = try .passkeyChoices(choices: fields.decode([PasskeyChoice].self, forKey: .choices))
		case "personRequired": self = .personRequired
		case "passkeyUsed": self = try .passkeyUsed(assertion: fields.decode(PasskeyAssertion.self, forKey: .assertion))
		case "passkeyCreated": self = try .passkeyCreated(created: fields.decode(CreatedPasskey.self, forKey: .created))
		case "passkeyExists": self = .passkeyExists
		case "ownShareLinks": self = try .ownShareLinks(links: fields.decode([OwnShareLink].self, forKey: .links))
		case "shareAccessLogs": self = try .shareAccessLogs(accountId: fields.decode(String.self, forKey: .accountId), linkId: fields.decode(String.self, forKey: .linkId), logs: fields.decode([ShareAccessLog].self, forKey: .logs))
		case "shareLinkRevoked": self = try .shareLinkRevoked(accountId: fields.decode(String.self, forKey: .accountId), linkId: fields.decode(String.self, forKey: .linkId))
		case "attachmentRenamed": self = try .attachmentRenamed(accountId: fields.decode(String.self, forKey: .accountId), attachmentId: fields.decode(String.self, forKey: .attachmentId))
		case "attachmentDeleted": self = try .attachmentDeleted(accountId: fields.decode(String.self, forKey: .accountId), attachmentId: fields.decode(String.self, forKey: .attachmentId))
		case "attachmentDownloaded": self = try .attachmentDownloaded(accountId: fields.decode(String.self, forKey: .accountId), attachmentId: fields.decode(String.self, forKey: .attachmentId))
		case "attachmentUploaded": self = try .attachmentUploaded(attachmentId: fields.decode(String.self, forKey: .attachmentId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision))
		case "teardown": self = try .teardown(failures: fields.decodeIfPresent([TeardownPhase].self, forKey: .failures) ?? [], scope: fields.decode(TeardownScope.self, forKey: .scope), status: fields.decode(TeardownStatus.self, forKey: .status))
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "RuntimeResponse"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case accepted, access, accountId, accounts, action, address, answer, assertion, attachmentId, baseShareUrl, choices, code, codeRequired, count, created, currentTeamId, deviceName, draft, enabled, failures, field, found, hardware, hasMore, hint, host, icon, inactivityTimeoutMs, invitationId, invitations, isRight, itemId, itemIds, items, key, kit, left, link, linkId, links, locksInMs, logins, logs, made, masterPasswordReentryPeriodMs, membersChanged, operationId, origins, outcome, page, passwords, pending, periodMs, reason, rejectionCode, replicaRevision, restartRequired, result, results, role, saved, scope, sessionId, sessions, setup, status, strength, suggestions, teamId, teamName, text, trashed, type, unlocked, user, userId, value, values, vaultId, vaultIdsDue, vaultsDueForOthers, words
	}
}

struct RuntimeStatusProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String?
	var accounts: [AccountStatus]
	var closed: Bool
	var pendingLocalChanges: Int? = nil
	var revision: String
}

struct SecureNoteItemData: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var customFields: [CustomField] = []
	var note: String
	var notes: String? = nil
	var tags: [String] = []
	var title: String
}

extension SecureNoteItemData {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		customFields = try fields.decodeIfPresent([CustomField].self, forKey: .customFields) ?? []
		note = try fields.decode(String.self, forKey: .note)
		notes = try fields.decodeIfPresent(String.self, forKey: .notes)
		tags = try fields.decodeIfPresent([String].self, forKey: .tags) ?? []
		title = try fields.decode(String.self, forKey: .title)
	}

	private enum CodingKeys: String, CodingKey {
		case customFields, note, notes, tags, title
	}
}

struct SeenPassword: Decodable, Hashable, Sendable, Unprinted {
	var itemId: String
	var sameAs: String? = nil
}

enum ServerSearch: Decodable, Hashable, Sendable, Unprinted {
	case found(sendsMail: Bool, serverUrl: String)
	case closed(hasSecret: Bool)
	case notEncrypted
	case keyChanged
	case noBittery
	case silent

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "found": self = try .found(sendsMail: fields.decode(Bool.self, forKey: .sendsMail), serverUrl: fields.decode(String.self, forKey: .serverUrl))
		case "closed": self = try .closed(hasSecret: fields.decode(Bool.self, forKey: .hasSecret))
		case "notEncrypted": self = .notEncrypted
		case "keyChanged": self = .keyChanged
		case "noBittery": self = .noBittery
		case "silent": self = .silent
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "ServerSearch"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case hasSecret, sendsMail, serverUrl, type
	}
}

struct ShareAccessLog: Decodable, Hashable, Sendable, Unprinted {
	var accessedAt: String
	var accessedByEmail: String?
	var id: String
	var success: Bool
	var tries: Int
}

enum ShareExpiration: String, Encodable, Hashable, Sendable {
	case _1hour = "1hour"
	case _1day = "1day"
	case _7days = "7days"
	case _14days = "14days"
	case _30days = "30days"
}

enum ShareLinkAccessMode: String, Encodable, Decodable, Hashable, Sendable {
	case anyone
	case emailRestricted = "email-restricted"
}

enum ShareLinkStatus: String, Decodable, Hashable, Sendable {
	case active
	case expired
	case exhausted
	case revoked
}

struct ShareLinkSummary: Decodable, Hashable, Sendable, Unprinted {
	var accessCount: Int
	var accessMode: ShareLinkAccessMode
	var allowedEmail: String?
	var createdAt: String
	var expiresAt: String
	var id: String
	var isOneTimeUse: Bool
	var status: ShareLinkStatus
}

enum ShareRefusal: String, Decodable, Hashable, Sendable {
	case itemMissing
	case readOnly
	case nothingToShare
}

struct SharedItemName: Decodable, Hashable, Sendable, Unprinted {
	var title: String
	var vaultId: String
	var vaultName: String
}

struct SimilarLogin: Decodable, Hashable, Sendable, Unprinted {
	var isSuspicious: Bool
	var login: LoginForPage
}

struct TagLook: Decodable, Hashable, Sendable, Unprinted {
	var color: Int
	var name: String
}

struct TeamMemberAccess: Decodable, Hashable, Sendable, Unprinted {
	var devices: [TeamMemberDevice]
	var shareLinks: [TeamMemberShareLink]
	var userId: String
	var vaults: [TeamMemberVaultAccess]
}

struct TeamMemberDevice: Decodable, Hashable, Sendable, Unprinted {
	var browserName: String?
	var deviceName: String?
	var id: String
	var lastActiveAt: String
	var osName: String?
}

struct TeamMemberShareLink: Decodable, Hashable, Sendable, Unprinted {
	var accessCount: Int
	var allowedEmail: String?
	var expiresAt: String
	var id: String
	var isExpired: Bool
	var status: ShareLinkStatus
}

struct TeamMemberVaultAccess: Decodable, Hashable, Sendable, Unprinted {
	var id: String
	var itemCount: Int
	var name: String
	var role: VaultRole
}

struct TeamPageData: Decodable, Hashable, Sendable, Unprinted {
	var invitations: [TeamPageInvitation]
	var lockedAccounts: [TeamPageLockedAccount]
	var members: [TeamPageMember]
	var team: TeamPageDetails?
	var user: TeamPageUser
}

struct TeamPageDetails: Decodable, Hashable, Sendable, Unprinted {
	var createdAt: String
	var id: String
	var imageUrl: String?
	var invitedBy: String?
	var name: String
	var updatedAt: String
	var userRole: TeamRole
	var waitingVaultCount: Int
}

struct TeamPageInvitation: Decodable, Hashable, Sendable, Unprinted {
	var createdAt: String
	var email: String
	var expiresAt: String
	var id: String
	var invitedBy: String
	var role: TeamRole
	var status: InvitationStatus
	var vaults: [NamedVaultAccess]
}

struct TeamPageLockedAccount: Decodable, Hashable, Sendable, Unprinted {
	var email: String
	var lockedAt: String
	var lockedBy: String
	var name: String
	var userId: String
}

struct TeamPageMember: Decodable, Hashable, Sendable, Unprinted {
	var canBeLocked: Bool
	var email: String
	var joinedAt: String
	var name: String
	var role: TeamRole
	var userId: String
	var waitingVaults: [NamedVaultAccess]
}

struct TeamPageProblem: Decodable, Hashable, Sendable, Unprinted {
	var code: ErrorCode
	var limitMegabytes: Int? = nil
	var message: String
	var requestId: String
	var retryAfterSeconds: Int?
	var retryable: Bool
	var status: Int
}

struct TeamPageUser: Decodable, Hashable, Sendable, Unprinted {
	var email: String
	var id: String
	var name: String
}

enum TeamRole: String, Encodable, Decodable, Hashable, Sendable {
	case owner
	case admin
	case member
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

enum TotpAlgorithm: String, Encodable, Decodable, Hashable, Sendable {
	case sha1 = "SHA1"
	case sha256 = "SHA256"
	case sha512 = "SHA512"
}

struct TotpSetup: Decodable, Hashable, Sendable, Unprinted {
	var accountName: String? = nil
	var algorithm: TotpAlgorithm
	var digits: Int
	var issuer: String? = nil
	var period: Int
	var secret: String
}

enum TravelModeCommandResult: Decodable, Hashable, Sendable, Unprinted {
	case confirmed
	case retryRequired
	case uncertain

	init(from decoder: any Decoder) throws {
		switch try decoder.container(keyedBy: CodingKeys.self).decode(String.self, forKey: .type) {
		case "confirmed": self = .confirmed
		case "retryRequired": self = .retryRequired
		case "uncertain": self = .uncertain
		default: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "TravelModeCommandResult"))
		}
	}

	private enum CodingKeys: String, CodingKey {
		case type
	}
}

struct TravelModeProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var isOn: Bool
	var revision: String
}

enum UnconfirmedKeyReason: String, Decodable, Hashable, Sendable {
	case replaced
	case notMadeByYou
}

struct UnsavedChange: Decodable, Hashable, Sendable, Unprinted {
	var acceptedAt: String
	var hasContent: Bool
	var isQuestion: Bool
	var items: [UnsavedItem]
	var kind: OperationProjectionKind
	var operationId: String
	var rejectionCode: String
	var vaultId: String
}

struct UnsavedItem: Decodable, Hashable, Sendable, Unprinted {
	var itemId: String
	var title: String?
}

struct UnsavedMark: Decodable, Hashable, Sendable, Unprinted {
	var itemCount: Int
	var operationId: String
	var rejectionCode: String
}

struct VaultAccess: Encodable, Hashable, Sendable, Unprinted {
	var role: VaultRole
	var vaultId: String
}

enum VaultColor: String, Encodable, Decodable, Hashable, Sendable {
	case teal
	case blue
	case green
	case ochre
	case orange
	case red
	case pink
	case gray
}

struct VaultHit: Decodable, Hashable, Sendable, Unprinted {
	var isNamed: Bool
	var itemCount: Int
	var vaultId: String
}

struct VaultMemberProjection: Decodable, Hashable, Sendable, Unprinted {
	var email: String
	var isUnconfirmed: Bool = false
	var isYou: Bool
	var name: String
	var role: VaultRole
	var userId: String
}

extension VaultMemberProjection {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		email = try fields.decode(String.self, forKey: .email)
		isUnconfirmed = try fields.decodeIfPresent(Bool.self, forKey: .isUnconfirmed) ?? false
		isYou = try fields.decode(Bool.self, forKey: .isYou)
		name = try fields.decode(String.self, forKey: .name)
		role = try fields.decode(VaultRole.self, forKey: .role)
		userId = try fields.decode(String.self, forKey: .userId)
	}

	private enum CodingKeys: String, CodingKey {
		case email, isUnconfirmed, isYou, name, role, userId
	}
}

struct VaultProjection: Decodable, Hashable, Sendable, Unprinted {
	var color: VaultColor
	var icon: String? = nil
	var imageUrl: String? = nil
	var isWaiting: Bool = false
	var keyRotationDue: Bool
	var members: [VaultMemberProjection]
	var name: String
	var role: VaultRole
	var shortForm: String? = nil
	var unconfirmedKeyId: String? = nil
	var unconfirmedKeyReason: UnconfirmedKeyReason? = nil
	var vaultId: String
	var vaultType: VaultProjectionType
}

extension VaultProjection {
	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		color = try fields.decode(VaultColor.self, forKey: .color)
		icon = try fields.decodeIfPresent(String.self, forKey: .icon)
		imageUrl = try fields.decodeIfPresent(String.self, forKey: .imageUrl)
		isWaiting = try fields.decodeIfPresent(Bool.self, forKey: .isWaiting) ?? false
		keyRotationDue = try fields.decode(Bool.self, forKey: .keyRotationDue)
		members = try fields.decode([VaultMemberProjection].self, forKey: .members)
		name = try fields.decode(String.self, forKey: .name)
		role = try fields.decode(VaultRole.self, forKey: .role)
		shortForm = try fields.decodeIfPresent(String.self, forKey: .shortForm)
		unconfirmedKeyId = try fields.decodeIfPresent(String.self, forKey: .unconfirmedKeyId)
		unconfirmedKeyReason = try fields.decodeIfPresent(UnconfirmedKeyReason.self, forKey: .unconfirmedKeyReason)
		vaultId = try fields.decode(String.self, forKey: .vaultId)
		vaultType = try fields.decode(VaultProjectionType.self, forKey: .vaultType)
	}

	private enum CodingKeys: String, CodingKey {
		case color, icon, imageUrl, isWaiting, keyRotationDue, members, name, role, shortForm, unconfirmedKeyId, unconfirmedKeyReason, vaultId, vaultType
	}
}

enum VaultProjectionType: String, Decodable, Hashable, Sendable {
	case personal
	case team
}

enum VaultRole: String, Encodable, Decodable, Hashable, Sendable {
	case owner
	case admin
	case member
	case readOnly = "read-only"
}

enum VaultTextPatch: Encodable, Hashable, Sendable, Unprinted {
	case unchanged
	case clear
	case set(String)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case .unchanged:
			try fields.encode("unchanged", forKey: .type)
		case .clear:
			try fields.encode("clear", forKey: .type)
		case let .set(value):
			try fields.encode("set", forKey: .type)
			try fields.encode(value, forKey: .value)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case type, value
	}
}

enum VersionToKeep: String, Encodable, Hashable, Sendable {
	case own
	case theirs
}

enum WordLanguage: String, Encodable, Decodable, Hashable, Sendable {
	case en
	case de
}

struct WritableVaultCatalogProjection: Decodable, Hashable, Sendable, Unprinted {
	var revision: String
	var vaults: [WritableVaultProjection]
}

struct WritableVaultProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String
	var color: VaultColor
	var icon: String? = nil
	var imageUrl: String? = nil
	var members: [VaultMemberProjection]
	var name: String
	var role: VaultRole
	var shortForm: String? = nil
	var vaultId: String
	var vaultType: VaultProjectionType
}

enum WrittenLine: Encodable, Hashable, Sendable, Unprinted {
	case loginTitle(text: String)
	case website(text: String)
	case cardNumber(text: String)
	case identityTitle(text: String)
	case personName(firstName: String, lastName: String)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .loginTitle(text):
			try fields.encode("loginTitle", forKey: .line)
			try fields.encode(text, forKey: .text)
		case let .website(text):
			try fields.encode("website", forKey: .line)
			try fields.encode(text, forKey: .text)
		case let .cardNumber(text):
			try fields.encode("cardNumber", forKey: .line)
			try fields.encode(text, forKey: .text)
		case let .identityTitle(text):
			try fields.encode("identityTitle", forKey: .line)
			try fields.encode(text, forKey: .text)
		case let .personName(firstName, lastName):
			try fields.encode("personName", forKey: .line)
			try fields.encode(firstName, forKey: .firstName)
			try fields.encode(lastName, forKey: .lastName)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case firstName, lastName, line, text
	}
}
