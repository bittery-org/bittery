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
	var pictureKey: String? = nil
	var secretKeyHint: String
	var serverUrl: String
	var teamAvatarUrl: String?
	var teamName: String?
}

struct AccountStatus: Decodable, Hashable, Sendable, Unprinted {
	var access: AccountAccessState
	var accountId: String
	var displayIdentity: AccountDisplayIdentity? = nil
	var inDesktopApp: AccountAccessState? = nil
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
		inDesktopApp = try fields.decodeIfPresent(AccountAccessState.self, forKey: .inDesktopApp)
		lostChanges = try fields.decodeIfPresent(Int.self, forKey: .lostChanges) ?? 0
		offline = try fields.decodeIfPresent(OfflineStatus.self, forKey: .offline)
		replicaRevision = try fields.decode(String.self, forKey: .replicaRevision)
		unsavedChanges = try fields.decodeIfPresent(Int.self, forKey: .unsavedChanges) ?? 0
		unsentChanges = try fields.decodeIfPresent(Int.self, forKey: .unsentChanges) ?? 0
		waitingReason = try fields.decodeIfPresent(AccountWaitingReason.self, forKey: .waitingReason)
	}

	private enum CodingKeys: String, CodingKey {
		case access, accountId, displayIdentity, inDesktopApp, lostChanges, offline, replicaRevision, unsavedChanges, unsentChanges, waitingReason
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
	case serverClosed
}

enum ActivityKind: String, Encodable, Hashable, Sendable {
	case interaction
	case focus
	case blur
}

struct Address: Encodable, Decodable, Hashable, Sendable, Unprinted {
	var city: String
	var country: String
	var id: String
	var state: String
	var street: String
	var zip: String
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
	var accessMode: ShareAccessMode
	var allowedEmail: String? = nil
	var expiresIn: ShareExpiration
	var includeOneTimeSecret: Bool
	var isOneTimeUse: Bool
	var showSenderName: Bool
}

struct CreatedShareLink: Decodable, Hashable, Sendable, Unprinted {
	var expiresAt: String
	var shareLinkId: String
	var shareUrl: String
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

struct EmergencyKit: Decodable, Hashable, Sendable, Unprinted {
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
	case serverClosed = "SERVER_CLOSED"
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
	case accountLocked = "ACCOUNT_LOCKED"
}

struct FormerMember: Decodable, Hashable, Sendable, Unprinted {
	var handled: Int
	var name: String
	var passwords: [SeenPassword]
	var userId: String
	var vaults: [EndedAccess]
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

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "text": self = try .text(fields.decode(String.self, forKey: .value))
		case "cardEnd": self = try .cardEnd(fields.decode(String.self, forKey: .value))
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

struct MadePassword: Decodable, Hashable, Sendable, Unprinted {
	var password: String
	var usedAt: String
	var waitsFor: String? = nil
	var website: String? = nil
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

enum ObservationRequest: Encodable, Hashable, Sendable, Unprinted {
	case itemList(accountId: String, place: ItemPlace, sorting: ItemSorting?, utcOffsetMinutes: Int)
	case itemPlaces(accountId: String)
	case passwordReport(accountId: String)
	case openItem(accountId: String, itemId: String)
	case runtimeStatus(accountId: String?)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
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
	var content: ItemProjection
	var listed: ListedItem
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
	case accountLocked = "ACCOUNT_LOCKED"
	case accountDeleted = "ACCOUNT_DELETED"
	case notApplied = "NOT_APPLIED"
	case outcomeUnknown = "OUTCOME_UNKNOWN"
	case rateLimited = "RATE_LIMITED"
	case connectionRequired = "CONNECTION_REQUIRED"
	case serverClosed = "SERVER_CLOSED"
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
	case itemList(ItemListProjection)
	case itemPlaces(ItemPlacesProjection)
	case passwordReport(PasswordReportProjection)
	case openItem(OpenItemProjection)
	case runtimeStatus(RuntimeStatusProjection)

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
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
	case makePassword(recipe: PasswordRecipe)
	case ratePassword(password: String)
	case readEmergencyKit(text: String)
	case inspectLocalData
	case resetLocalData
	case saveUnsavedChange(accountId: String, operationId: String, vaultId: String)
	case dismissUnsavedChange(accountId: String, operationId: String)
	case chooseVersion(accountId: String, guard: ItemEditGuard, keep: VersionToKeep, operationId: String)
	case findServer(address: String, insecureTransportConfirmed: Bool)
	case readSecretKeyHint(email: String, insecureTransportConfirmed: Bool, serverUrl: String)
	case signIn(email: String, insecureTransportConfirmed: Bool, masterPassword: String, secretKey: String, serverUrl: String)
	case biometricAvailability(accountIds: [String])
	case setBiometricEnabled(accountId: String, enabled: Bool)
	case biometricUnlockAccounts(accountIds: [String], promptMessage: String)
	case setMasterPasswordReentryPeriod(periodMs: String)
	case localSecuritySettings(accountId: String)
	case setInactivityTimeout(accountId: String, timeoutMs: String)
	case recordActivity(accountId: String, kind: ActivityKind)
	case recheckDevice
	case networkReturned
	case quickUnlockAccounts(accountIds: [String], masterPassword: String)
	case quickUnlock(accountId: String, masterPassword: String)
	case lock(accountId: String)
	case removeAccount(accountId: String)
	case createItem(accountId: String, draft: EditableItemDraft, vaultId: String)
	case updateItem(accountId: String, draft: EditableItemDraft, guard: ItemEditGuard, itemId: String, removedPasskeys: [String] = [])
	case setLoginPassword(accountId: String, itemId: String, password: String)
	case duplicateItem(accountId: String, sourceGuard: ItemDuplicateGuard, sourceItemId: String, title: String)
	case setItemFavorite(accountId: String, favorite: Bool, itemId: String)
	case searchItems(accountId: String, query: String, vaultId: String?)
	case suggestItemValues(accountId: String, vaultId: String, written: WrittenLine?)
	case countTwins(accountId: String, category: ItemCategory, title: String, vaultId: String)
	case readTotpLink(link: String)
	case readItemValue(accountId: String, itemId: String, step: ItemStep)
	case noteItemUsed(accountId: String, itemId: String)
	case noteVaultOpened(accountId: String, vaultId: String)
	case noteMadePassword(accountId: String, address: String?, password: String, waitsFor: String?)
	case readMadePasswords(accountId: String)
	case setLeakCheck(accountId: String, isOn: Bool)
	case trashItem(accountId: String, itemId: String)
	case restoreItem(accountId: String, itemId: String)
	case moveItem(accountId: String, itemId: String, targetVaultId: String)
	case permanentlyDeleteItem(accountId: String, itemId: String)
	case createShare(accountId: String, draft: CreateShareDraft, itemId: String)
	case listItemShareLinks(accountId: String, itemId: String)
	case listOwnShareLinks(accountId: String)
	case listShareAccessLogs(accountId: String, itemId: String, linkId: String)
	case revokeShareLink(accountId: String, itemId: String, linkId: String)
	case renameAttachment(accountId: String, attachmentId: String, name: String)
	case deleteAttachment(accountId: String, attachmentId: String)
	case itemTotp(accountId: String, itemId: String)
	case downloadAttachment(accountId: String, attachmentId: String)
	case uploadAttachment(accountId: String, contentType: String, fileSize: String, itemId: String, name: String)

	func encode(to encoder: any Encoder) throws {
		var fields = encoder.container(keyedBy: CodingKeys.self)
		switch self {
		case let .makePassword(recipe):
			try fields.encode("makePassword", forKey: .type)
			try fields.encode(recipe, forKey: .recipe)
		case let .ratePassword(password):
			try fields.encode("ratePassword", forKey: .type)
			try fields.encode(password, forKey: .password)
		case let .readEmergencyKit(text):
			try fields.encode("readEmergencyKit", forKey: .type)
			try fields.encode(text, forKey: .text)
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
		case let .chooseVersion(accountId, `guard`, keep, operationId):
			try fields.encode("chooseVersion", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(`guard`, forKey: .`guard`)
			try fields.encode(keep, forKey: .keep)
			try fields.encode(operationId, forKey: .operationId)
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
		case let .recordActivity(accountId, kind):
			try fields.encode("recordActivity", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(kind, forKey: .kind)
		case .recheckDevice:
			try fields.encode("recheckDevice", forKey: .type)
		case .networkReturned:
			try fields.encode("networkReturned", forKey: .type)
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
		case let .createItem(accountId, draft, vaultId):
			try fields.encode("createItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(draft, forKey: .draft)
			try fields.encode(vaultId, forKey: .vaultId)
		case let .updateItem(accountId, draft, `guard`, itemId, removedPasskeys):
			try fields.encode("updateItem", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(draft, forKey: .draft)
			try fields.encode(`guard`, forKey: .`guard`)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(removedPasskeys, forKey: .removedPasskeys)
		case let .setLoginPassword(accountId, itemId, password):
			try fields.encode("setLoginPassword", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(password, forKey: .password)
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
		case let .setLeakCheck(accountId, isOn):
			try fields.encode("setLeakCheck", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(isOn, forKey: .isOn)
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
		case let .renameAttachment(accountId, attachmentId, name):
			try fields.encode("renameAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(attachmentId, forKey: .attachmentId)
			try fields.encode(name, forKey: .name)
		case let .deleteAttachment(accountId, attachmentId):
			try fields.encode("deleteAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(attachmentId, forKey: .attachmentId)
		case let .itemTotp(accountId, itemId):
			try fields.encode("itemTotp", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(itemId, forKey: .itemId)
		case let .downloadAttachment(accountId, attachmentId):
			try fields.encode("downloadAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(attachmentId, forKey: .attachmentId)
		case let .uploadAttachment(accountId, contentType, fileSize, itemId, name):
			try fields.encode("uploadAttachment", forKey: .type)
			try fields.encode(accountId, forKey: .accountId)
			try fields.encode(contentType, forKey: .contentType)
			try fields.encode(fileSize, forKey: .fileSize)
			try fields.encode(itemId, forKey: .itemId)
			try fields.encode(name, forKey: .name)
		}
	}

	private enum CodingKeys: String, CodingKey {
		case `guard`, accountId, accountIds, address, attachmentId, category, contentType, draft, email, enabled, favorite, fileSize, insecureTransportConfirmed, isOn, itemId, keep, kind, link, linkId, masterPassword, name, operationId, password, periodMs, promptMessage, query, recipe, removedPasskeys, secretKey, serverUrl, sourceGuard, sourceItemId, step, targetVaultId, text, timeoutMs, title, type, vaultId, waitsFor, written
	}
}

enum RuntimeResponse: Decodable, Hashable, Sendable, Unprinted {
	case passwordMade(made: NewPassword)
	case passwordRated(strength: NewPasswordStrength)
	case itemTotp(code: String)
	case emergencyKitRead(kit: EmergencyKit?)
	case activityRecorded
	case networkReturnNoted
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
	case serverSearched(answer: ServerSearch)
	case secretKeyHintRead(hint: String?)
	case signedIn(accountId: String, userId: String)
	case accessChanged(access: AccountAccessState, accountId: String)
	case accepted(itemId: String, operationId: String, replicaRevision: String)
	case itemEditNotSaved(operationId: String, rejectionCode: String)
	case itemDraftRefused(field: ItemDraftField)
	case importBatchAccepted(itemIds: [String], operationId: String, replicaRevision: String, vaultId: String)
	case shareLinkCreated(accountId: String, itemId: String, link: CreatedShareLink)
	case shareLinkRefused(reason: ShareRefusal)
	case itemShareLinks(accountId: String, baseShareUrl: String, itemId: String, links: [ShareLinkSummary])
	case noted
	case madePasswords(passwords: [MadePassword])
	case itemsFound(found: ItemSearchResult)
	case itemValueRead(String)
	case itemValuesSuggested(suggestions: ItemSuggestions)
	case twinsCounted(count: Int)
	case totpLinkRead(setup: TotpSetup?)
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
		case "passwordMade": self = try .passwordMade(made: fields.decode(NewPassword.self, forKey: .made))
		case "passwordRated": self = try .passwordRated(strength: fields.decode(NewPasswordStrength.self, forKey: .strength))
		case "itemTotp": self = try .itemTotp(code: fields.decode(String.self, forKey: .code))
		case "emergencyKitRead": self = try .emergencyKitRead(kit: fields.decodeIfPresent(EmergencyKit.self, forKey: .kit))
		case "activityRecorded": self = .activityRecorded
		case "networkReturnNoted": self = .networkReturnNoted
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
		case "serverSearched": self = try .serverSearched(answer: fields.decode(ServerSearch.self, forKey: .answer))
		case "secretKeyHintRead": self = try .secretKeyHintRead(hint: fields.decodeIfPresent(String.self, forKey: .hint))
		case "signedIn": self = try .signedIn(accountId: fields.decode(String.self, forKey: .accountId), userId: fields.decode(String.self, forKey: .userId))
		case "accessChanged": self = try .accessChanged(access: fields.decode(AccountAccessState.self, forKey: .access), accountId: fields.decode(String.self, forKey: .accountId))
		case "accepted": self = try .accepted(itemId: fields.decode(String.self, forKey: .itemId), operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision))
		case "itemEditNotSaved": self = try .itemEditNotSaved(operationId: fields.decode(String.self, forKey: .operationId), rejectionCode: fields.decode(String.self, forKey: .rejectionCode))
		case "itemDraftRefused": self = try .itemDraftRefused(field: fields.decode(ItemDraftField.self, forKey: .field))
		case "importBatchAccepted": self = try .importBatchAccepted(itemIds: fields.decode([String].self, forKey: .itemIds), operationId: fields.decode(String.self, forKey: .operationId), replicaRevision: fields.decode(String.self, forKey: .replicaRevision), vaultId: fields.decode(String.self, forKey: .vaultId))
		case "shareLinkCreated": self = try .shareLinkCreated(accountId: fields.decode(String.self, forKey: .accountId), itemId: fields.decode(String.self, forKey: .itemId), link: fields.decode(CreatedShareLink.self, forKey: .link))
		case "shareLinkRefused": self = try .shareLinkRefused(reason: fields.decode(ShareRefusal.self, forKey: .reason))
		case "itemShareLinks": self = try .itemShareLinks(accountId: fields.decode(String.self, forKey: .accountId), baseShareUrl: fields.decode(String.self, forKey: .baseShareUrl), itemId: fields.decode(String.self, forKey: .itemId), links: fields.decode([ShareLinkSummary].self, forKey: .links))
		case "noted": self = .noted
		case "madePasswords": self = try .madePasswords(passwords: fields.decode([MadePassword].self, forKey: .passwords))
		case "itemsFound": self = try .itemsFound(found: fields.decode(ItemSearchResult.self, forKey: .found))
		case "itemValueRead": self = try .itemValueRead(fields.decode(String.self, forKey: .value))
		case "itemValuesSuggested": self = try .itemValuesSuggested(suggestions: fields.decode(ItemSuggestions.self, forKey: .suggestions))
		case "twinsCounted": self = try .twinsCounted(count: fields.decode(Int.self, forKey: .count))
		case "totpLinkRead": self = try .totpLinkRead(setup: fields.decodeIfPresent(TotpSetup.self, forKey: .setup))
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
		case access, accountId, accounts, answer, attachmentId, baseShareUrl, code, count, enabled, failures, field, found, hardware, hint, inactivityTimeoutMs, itemId, itemIds, kit, link, linkId, links, logs, made, masterPasswordReentryPeriodMs, operationId, passwords, periodMs, reason, rejectionCode, replicaRevision, restartRequired, scope, setup, status, strength, suggestions, type, userId, value, vaultId
	}
}

struct RuntimeStatusProjection: Decodable, Hashable, Sendable, Unprinted {
	var accountId: String?
	var accounts: [AccountStatus]
	var closed: Bool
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
	case noBittery
	case silent

	init(from decoder: any Decoder) throws {
		let fields = try decoder.container(keyedBy: CodingKeys.self)
		switch try fields.decode(String.self, forKey: .type) {
		case "found": self = try .found(sendsMail: fields.decode(Bool.self, forKey: .sendsMail), serverUrl: fields.decode(String.self, forKey: .serverUrl))
		case "closed": self = try .closed(hasSecret: fields.decode(Bool.self, forKey: .hasSecret))
		case "notEncrypted": self = .notEncrypted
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
	var failureReason: String?
	var id: String
	var ipAddress: String?
	var success: Bool
	var userAgent: String?
}

enum ShareAccessMode: String, Encodable, Decodable, Hashable, Sendable {
	case anyone
	case emailRestricted = "email-restricted"
}

enum ShareExpiration: String, Encodable, Hashable, Sendable {
	case _1hour = "1hour"
	case _1day = "1day"
	case _7days = "7days"
	case _14days = "14days"
	case _30days = "30days"
}

enum ShareLinkStatus: String, Decodable, Hashable, Sendable {
	case active
	case expired
	case exhausted
	case revoked
}

struct ShareLinkSummary: Decodable, Hashable, Sendable, Unprinted {
	var accessCount: Int
	var accessMode: ShareAccessMode
	var allowedEmail: String?
	var createdAt: String
	var expiresAt: String
	var id: String
	var isOneTimeUse: Bool
	var lastAccessedAt: String?
	var maxAccessCount: Int?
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

struct TagLook: Decodable, Hashable, Sendable, Unprinted {
	var color: Int
	var name: String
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

enum VaultColor: String, Decodable, Hashable, Sendable {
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
	var isYou: Bool
	var name: String
	var role: VaultProjectionRole
	var userId: String
}

struct VaultProjection: Decodable, Hashable, Sendable, Unprinted {
	var color: VaultColor
	var icon: String? = nil
	var imageUrl: String? = nil
	var keyRotationDue: Bool
	var members: [VaultMemberProjection]
	var name: String
	var role: VaultProjectionRole
	var shortForm: String? = nil
	var unconfirmedKeyId: String? = nil
	var vaultId: String
	var vaultType: VaultProjectionType
}

enum VaultProjectionRole: String, Decodable, Hashable, Sendable {
	case owner
	case admin
	case member
	case readOnly = "read-only"
}

enum VaultProjectionType: String, Decodable, Hashable, Sendable {
	case personal
	case team
}

enum VersionToKeep: String, Encodable, Hashable, Sendable {
	case own
	case theirs
}

enum WordLanguage: String, Encodable, Decodable, Hashable, Sendable {
	case en
	case de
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
