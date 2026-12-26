import Foundation

/// The lines of a form that hold one text.
enum TextName: String, Codable, Hashable, CaseIterable {
	case title, website, username, password, notes, note
	case holder, cardNumber, expiryDate, cvv, pin, billingAddress
	case firstName, middleName, lastName, email, dateOfBirth
	case identityCard, passport, license, ssn
	case codeKey, codeAccount, codeIssuer
}

/// A line that only stands in the form if somebody wants it.
enum OptionalLine: Codable, Hashable {
	case text(TextName)
	case codeKind, tags
}

struct CodeKind: Codable, Hashable {
	var algorithm = TotpAlgorithm.sha1
	var digits = 6
	var period = 30
}

struct Website: Codable, Identifiable, Hashable {
	var id = UUID().uuidString
	var url = ""
}

/// What stands in the form, as somebody reads it. Core checks it and brings it into the form in which it is
/// stored, and it leaves alone whatever nobody has touched.
struct EntryDraft: Hashable {
	var category: ItemCategory
	var vaultId: String
	private var texts: [TextName: String] = [:]
	var code = CodeKind()
	var websites: [Website] = []
	var phones: [PhoneNumber] = []
	var addresses: [Address] = []
	var fields: [CustomField] = []
	var tags: [String] = []
	var files: [EntryFile] = []
	/// They come from a website and can only go.
	private(set) var passkeys: [PublicPasskey] = []
	var lines: Set<OptionalLine> = []
	/// The lines and entries that go when the form is saved. Until then somebody can bring them back.
	var removed: Set<String> = []
	/// There is a key already. The form does not show it, and an empty line leaves it as it is.
	private(set) var hasStoredKey = false
	private let before: PublicItemDraft?

	subscript(name: TextName) -> String {
		get { texts[name] ?? "" }
		set { texts[name] = newValue }
	}

	/// A new Item.
	init(category: ItemCategory, vaultId: String, title: String = "") {
		(self.category, self.vaultId, before) = (category, vaultId, nil)
		self[.title] = title
		if category == .identity {
			lines = [.text(.dateOfBirth), .text(.email), .text(.identityCard)]
			(phones, addresses) = ([.empty], [.empty])
		}
	}

	/// One that is there.
	init(_ item: ItemProjection) {
		(category, vaultId, before) = (item.data.category, item.vaultId, item.data)
		files = item.attachments.map { EntryFile(id: $0.attachmentId, name: $0.name, size: $0.fileSize) }
		hasStoredKey = item.hasTotp
		switch item.data {
		case .login(let data):
			read([
				.title: data.title, .website: shortWebsite(data.url), .username: data.username, .password: data.password,
				.notes: data.notes, .codeIssuer: data.totpIssuer, .codeAccount: data.totpAccountName,
			])
			websites = data.urls.map { Website(url: shortWebsite($0) ?? "") }
			passkeys = data.passkeys
			(fields, tags) = (data.customFields, data.tags)
			code = CodeKind(data.totpAlgorithm, data.totpDigits, data.totpPeriod)
			if hasStoredKey { lines.insert(.text(.codeKey)) }
		case .secureNote(let data):
			read([.title: data.title, .note: data.note])
			(fields, tags) = (data.customFields, data.tags)
		case .creditCard(let data):
			read([
				.title: data.title, .cardNumber: data.cardNumber.map(Stored.cardNumber), .expiryDate: data.expiryDate.map(Stored.expiryDate),
				.cvv: data.cvv, .pin: data.pin, .holder: data.cardholderName, .billingAddress: data.billingAddress, .notes: data.notes,
			])
			(fields, tags) = (data.customFields, data.tags)
		case .identity(let data):
			read([
				.title: data.title, .firstName: data.firstName, .middleName: data.middleName, .lastName: data.lastName,
				.email: data.email, .dateOfBirth: data.dateOfBirth.map(Birthday.shown), .identityCard: data.identityCardNumber,
				.passport: data.passportNumber, .license: data.driversLicense, .ssn: data.ssn, .notes: data.notes,
			])
			(fields, tags, phones) = (data.customFields, data.tags, data.phoneNumbers)
			addresses = data.addresses.isEmpty ? [.empty] : data.addresses
		case .authenticator(let data):
			read([.title: data.title, .codeAccount: data.totpAccountName, .codeIssuer: data.totpIssuer, .notes: data.notes])
			(fields, tags) = (data.customFields, data.tags)
			code = CodeKind(data.totpAlgorithm, data.totpDigits, data.totpPeriod)
			// Mostly the service is the name of the Item, and nobody has to read it twice.
			if data.totpIssuer == data.title { lines.remove(.text(.codeIssuer)) }
		}
		if code != CodeKind() { lines.insert(.codeKind) }
		if !tags.isEmpty { lines.insert(.tags) }
	}

	private mutating func read(_ values: [TextName: String?]) {
		for (name, value) in values {
			guard let value, !value.isEmpty else { continue }
			self[name] = value
			if Self.optional.contains(name) { lines.insert(.text(name)) }
		}
	}

	private static let optional: Set<TextName> = [
		.notes, .codeIssuer, .billingAddress, .middleName, .email, .dateOfBirth, .identityCard, .passport, .license, .ssn,
	]

	/// What outlives a Lock. Files are not in it: they can be large, and somebody chooses them again.
	struct Kept: Codable, Equatable {
		var category: ItemCategory
		var vaultId: String
		var texts: [TextName: String]
		var code: CodeKind
		var websites: [Website]
		var phones: [PhoneNumber]
		var addresses: [Address]
		var fields: [CustomField]
		var tags: [String]
		var lines: Set<OptionalLine>
		var removed: Set<String>
	}

	var kept: Kept {
		Kept(
			category: category, vaultId: vaultId, texts: texts, code: code, websites: websites, phones: phones, addresses: addresses, fields: fields,
			tags: tags, lines: lines, removed: removed.subtracting(files.map(\.id)))
	}

	mutating func bringBack(_ kept: Kept) {
		(category, vaultId, texts, code) = (kept.category, kept.vaultId, kept.texts, kept.code)
		(websites, phones, addresses, fields) = (kept.websites, kept.phones, kept.addresses, kept.fields)
		(tags, lines, removed) = (kept.tags, kept.lines, kept.removed)
	}

	/// Another kind. What it has no line for stays in here, for whoever changes back.
	mutating func change(to blank: EntryDraft) {
		// The text of a note and the note of everything else are the same to whoever wrote them.
		if category != blank.category {
			let (from, to) = blank.category == .secureNote ? (TextName.notes, TextName.note) : (.note, .notes)
			if !self[from].isEmpty { (self[to], self[from]) = (self[from], "") }
			if !self[.notes].isEmpty { lines.insert(.text(.notes)) }
		}
		category = blank.category
		if phones.isEmpty { phones = blank.phones }
		if addresses.isEmpty { addresses = blank.addresses }
		lines.formUnion(blank.lines)
	}

	/// Whether this kind has a line for it.
	func shows(_ name: TextName) -> Bool {
		switch name {
		case .title: true
		case .notes: category != .secureNote
		case .note: category == .secureNote
		case .website, .username, .password: category == .login
		case .codeKey, .codeAccount, .codeIssuer: category == .login || category == .authenticator
		case .holder, .cardNumber, .expiryDate, .cvv, .pin, .billingAddress: category == .creditCard
		case .firstName, .middleName, .lastName, .email, .dateOfBirth, .identityCard, .passport, .license, .ssn: category == .identity
		}
	}

	/// What a link for one-time codes says about them.
	mutating func take(_ setup: TotpSetup) {
		self[.codeKey] = setup.secret
		if let issuer = setup.issuer { self[.codeIssuer] = issuer }
		if let name = setup.accountName { self[.codeAccount] = name }
		if self[.title].isEmpty { self[.title] = setup.issuer ?? setup.accountName ?? "" }
		code = CodeKind(setup.algorithm, setup.digits, setup.period)
		if code != CodeKind() { lines.insert(.codeKind) }
		if category == .authenticator, let issuer = setup.issuer, issuer != self[.title] { lines.insert(.text(.codeIssuer)) }
	}

	/// The passkeys that go when the form is saved.
	var removedPasskeys: [String] { passkeys.map(\.credentialId).filter(removed.contains) }

	/// What goes to Core. It says nothing about the content to anybody else.
	var written: EditableItemDraft {
		func text(_ name: TextName) -> String? { removed.contains(name.rawValue) ? nil : self[name] }
		func left<Entry: Identifiable>(_ entries: [Entry]) -> [Entry] where Entry.ID == String {
			entries.filter { !removed.contains($0.id) }
		}
		let custom = fields.filter { !removed.contains($0.id) }
		let title = self[.title]
		switch category {
		case .login:
			var data = EditableLoginItemData(title: title)
			if case .login(let was)? = before { data.note = was.note }
			(data.customFields, data.tags) = (custom, tags)
			(data.url, data.urls) = (text(.website), left(websites).map(\.url))
			(data.username, data.password, data.notes) = (text(.username), text(.password), text(.notes))
			// Without a word about it Core keeps the key, and an empty one takes it away.
			let key = self[.codeKey]
			data.totpSecret = removed.contains(TextName.codeKey.rawValue) ? "" : key.isEmpty ? nil : key
			(data.totpIssuer, data.totpAccountName) = (text(.codeIssuer), text(.codeAccount))
			if hasStoredKey || !key.isEmpty {
				(data.totpAlgorithm, data.totpDigits, data.totpPeriod) = code.named(before: before)
			}
			return .login(data: data)
		case .secureNote:
			var data = SecureNoteItemData(note: self[.note], title: title)
			if case .secureNote(let was)? = before { data.notes = was.notes }
			(data.customFields, data.tags) = (custom, tags)
			return .secureNote(data: data)
		case .creditCard:
			var data = CreditCardItemData(title: title)
			if case .creditCard(let was)? = before { data = was }
			(data.title, data.customFields, data.tags) = (title, custom, tags)
			(data.cardNumber, data.expiryDate, data.cvv, data.pin) = (text(.cardNumber), text(.expiryDate), text(.cvv), text(.pin))
			(data.cardholderName, data.billingAddress, data.notes) = (text(.holder), text(.billingAddress), text(.notes))
			return .creditCard(data: data)
		case .identity:
			var data = IdentityItemData(title: title)
			if case .identity(let was)? = before { data = was }
			(data.title, data.customFields, data.tags) = (title, custom, tags)
			(data.firstName, data.middleName, data.lastName) = (text(.firstName), text(.middleName), text(.lastName))
			data.email = text(.email)
			// A date that an import wrote in another way stays like that, unless somebody writes a new one.
			let isSameDay = data.dateOfBirth.map(Birthday.shown) == text(.dateOfBirth)
			if !isSameDay { data.dateOfBirth = text(.dateOfBirth).map(Birthday.stored) }
			(data.identityCardNumber, data.passportNumber) = (text(.identityCard), text(.passport))
			(data.driversLicense, data.ssn, data.notes) = (text(.license), text(.ssn), text(.notes))
			data.phoneNumbers = phones.filter { !removed.contains($0.id) }
			data.addresses = addresses.filter { !removed.contains($0.id) }
			return .identity(data: data)
		case .authenticator:
			var data = AuthenticatorItemData(title: title, totpSecret: self[.codeKey])
			if case .authenticator(let was)? = before { data.linkedItemId = was.linkedItemId }
			(data.customFields, data.tags, data.notes) = (custom, tags, text(.notes))
			(data.totpAccountName, data.totpIssuer) = (text(.codeAccount), text(.codeIssuer))
			(data.totpAlgorithm, data.totpDigits, data.totpPeriod) = code.named(before: before)
			return .authenticator(data: data)
		}
	}
}

extension CodeKind {
	/// An Item that did not say how its codes are made does not say it afterwards, unless somebody chose another way.
	fileprivate func named(before: PublicItemDraft?) -> (TotpAlgorithm?, Int?, Int?) {
		let was: (algorithm: TotpAlgorithm?, digits: Int?, period: Int?)
		switch before {
		case .login(let data): was = (data.totpAlgorithm, data.totpDigits, data.totpPeriod)
		case .authenticator(let data): was = (data.totpAlgorithm, data.totpDigits, data.totpPeriod)
		default: return (algorithm, digits, period)
		}
		return self == CodeKind(was.algorithm, was.digits, was.period) ? was : (algorithm, digits, period)
	}

	fileprivate init(_ algorithm: TotpAlgorithm?, _ digits: Int?, _ period: Int?) {
		self.init(algorithm: algorithm ?? .sha1, digits: digits ?? 6, period: period ?? 30)
	}
}
