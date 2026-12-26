import SwiftUI

/// The one Item that is open. Only its values cross from Core, and they go with a Lock.
@MainActor @Observable
final class OpenItemModel {
	private(set) var item: OpenedItem?
	/// It was here and is gone, or in the Trash, or somebody may not see it any more.
	private(set) var isGone = false
	private(set) var code: String?
	private(set) var isCodeBroken = false
	/// Counts until the page closes.
	/// Which of the hidden values somebody looks at, each by a name of its own.
	private(set) var shown: Set<String> = []
	let itemId: String
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, itemId: String, messages: Messages) {
		(self.core, self.accountId, self.itemId, self.messages) = (core, accountId, itemId, messages)
	}

	func watch() async {
		await core.watch(.openItem(accountId: accountId, itemId: itemId)) {
			guard case .openItem(let opened)? = $0 else { return forget() }
			item = opened.item
			// What was not saved keeps its page, because the question about it stands there.
			isGone = item.map { $0.content.deletedAt != nil && $0.content.unsaved == nil } ?? true
		}
		forget()
	}

	func readCode() async {
		guard case .succeeded(.itemTotp(let code)) = await core.request(.itemTotp(accountId: accountId, itemId: itemId)) else {
			(self.code, isCodeBroken) = (nil, true)
			return
		}
		(self.code, isCodeBroken) = (code, false)
	}

	func toggleFavorite() async {
		guard let item else { return }
		let request = RuntimeRequest.setItemFavorite(accountId: accountId, favorite: !item.content.favorite, itemId: itemId)
		if case .failed(let error) = await core.request(request) { messages.problem(error.text) }
	}

	/// Core has the Item under the same name in the other Vault at once, and tells the Server later.
	func move(to target: VaultProjection) async {
		guard let item = item?.content else { return }
		let back = item.vaultId
		if await done(.moveItem(accountId: accountId, itemId: itemId, targetVaultId: target.vaultId)) {
			messages.say(.itemMoved(title: item.data.title, vault: target.name), undo: undoing(.moveItem(accountId: accountId, itemId: itemId, targetVaultId: back)))
		}
	}

	func trash() async {
		guard let item = item?.content else { return }
		if await done(.trashItem(accountId: accountId, itemId: itemId)) {
			isGone = true
			messages.say(.itemTrashed(title: item.data.title), undo: undoing(.restoreItem(accountId: accountId, itemId: itemId)))
		}
	}

	/// Answers the copy.
	func duplicate() async -> String? {
		guard let item = item?.content, let asShown = item.duplicateSourceGuard else { return nil }
		let title = String(localized: .itemDuplicateTitle(title: item.data.title))
		switch await core.request(.duplicateItem(accountId: accountId, sourceGuard: asShown, sourceItemId: itemId, title: title)) {
		case .succeeded(.accepted(let copy, _, _)): return copy
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		case .failed(let error): messages.problem(error.text)
		}
		return nil
	}

	/// One of two versions counts from now on. The other password is among the earlier ones.
	func choose(_ keep: VersionToKeep) async {
		guard let item = item?.content, let own = item.ownVersion, let asShown = item.editGuard else { return }
		switch await core.request(.chooseVersion(accountId: accountId, guard: asShown, keep: keep, operationId: own.operationId)) {
		case .succeeded(.versionChosen):
			let isPassword = own.differs.contains("password")
			messages.say(!isPassword ? .versionChosen : keep == .own ? .versionOwnCounts : .versionTheirsCounts)
		case .succeeded: messages.problem(.versionChangedAgain)
		case .failed(let error): messages.problem(error.text)
		}
	}

	private func done(_ request: RuntimeRequest) async -> Bool {
		guard case .failed(let error) = await core.request(request) else { return true }
		messages.problem(error.text)
		return false
	}

	/// It works after the page is gone, too.
	private func undoing(_ request: RuntimeRequest) -> @MainActor () -> Void {
		{ [core, messages] in
			Task { if case .failed(let error) = await core.request(request) { messages.problem(error.text) } }
		}
	}

	private func forget() { (item, code, shown) = (nil, nil, []) }

	func toggle(_ name: String) { shown.formSymmetricDifference([name]) }
}

/// One line below the sign-in: what it is called, and what it says.
struct ItemValue: Identifiable, Equatable {
	let id: String
	let label: String
	let text: String
	var isSecret = false
}

extension PublicItemDraft {
	var title: String {
		switch self {
		case .login(let data): data.title
		case .secureNote(let data): data.title
		case .creditCard(let data): data.title
		case .identity(let data): data.title
		case .authenticator(let data): data.title
		}
	}

	var category: ItemCategory {
		switch self {
		case .login: .login
		case .secureNote: .secureNote
		case .creditCard: .creditCard
		case .identity: .identity
		case .authenticator: .authenticator
		}
	}

	var tags: [String] {
		switch self {
		case .login(let data): data.tags
		case .secureNote(let data): data.tags
		case .creditCard(let data): data.tags
		case .identity(let data): data.tags
		case .authenticator(let data): data.tags
		}
	}

	var notes: String? {
		switch self {
		case .login(let data): data.notes ?? data.note
		case .secureNote: nil
		case .creditCard(let data): data.notes
		case .identity(let data): data.notes
		case .authenticator(let data): data.notes
		}
	}

	var totpPeriod: Int {
		let period: Int? = switch self {
		case .login(let data): data.totpPeriod
		case .secureNote: nil
		case .creditCard(let data): data.totpPeriod
		case .identity(let data): data.totpPeriod
		case .authenticator(let data): data.totpPeriod
		}
		return max(1, period ?? 30)
	}

	func value(of step: ItemStep) -> String? {
		switch (self, step) {
		case (.login(let data), .address): data.url
		case (.login(let data), .username): data.username
		case (.login(let data), .password): data.password
		case (.creditCard(let data), .number): data.cardNumber?.filter { !$0.isWhitespace }
		case (.creditCard(let data), .expiry): data.expiryDate
		case (.creditCard(let data), .cvv): data.cvv
		case (.secureNote(let data), .note): data.note
		case (.identity(let data), .postalAddress): data.addresses.first.map { ([data.fullName] + $0.lines).filter { !$0.isEmpty }.joined(separator: "\n") }
		default: nil
		}
	}

	/// Everything that is not a step of signing in.
	var values: [ItemValue] {
		var values: [ItemValue] = []
		func add(_ label: String, _ text: String?, isSecret: Bool = false) {
			guard let text, !text.isEmpty else { return }
			values.append(ItemValue(id: "\(values.count)", label: label, text: text, isSecret: isSecret))
		}
		func add(_ label: LocalizedStringResource, _ text: String?, isSecret: Bool = false) {
			add(String(localized: label), text, isSecret: isSecret)
		}
		var custom: [CustomField] = []
		switch self {
		case .login(let data):
			custom = data.customFields
			// The first one stands below the name.
			for url in data.urls { add(.itemValueWebsite, url) }
		case .secureNote(let data): custom = data.customFields
		case .creditCard(let data):
			custom = data.customFields
			add(.itemValuePin, data.pin, isSecret: true)
			add(.itemValueHolder, data.cardholderName)
			add(.itemValueBillingAddress, data.billingAddress)
		case .identity(let data):
			custom = data.customFields
			// With an address the name stands above it, as on a letter.
			if data.addresses.isEmpty { add(.itemValueName, data.fullName) }
			add(.itemValueBirthday, data.dateOfBirth.map(birthday))
			for phone in data.phoneNumbers { add(phone.word, phone.number) }
			add(.itemValueEmail, data.email)
			add(.itemValueSsn, data.ssn, isSecret: true)
			add(.itemValueIdCard, data.identityCardNumber, isSecret: true)
			add(.itemValuePassport, data.passportNumber, isSecret: true)
			add(.itemValueLicense, data.driversLicense, isSecret: true)
			for address in data.addresses.dropFirst() { add(.itemValueAnotherAddress, address.lines.joined(separator: "\n")) }
		case .authenticator(let data):
			custom = data.customFields
			add(.itemValueAccount, data.totpAccountName)
			if data.totpIssuer != data.title { add(.itemValueIssuer, data.totpIssuer) }
		}
		for field in custom {
			add(field.label.isEmpty ? String(localized: .itemValueField) : field.label, field.value, isSecret: field.type == .password)
		}
		return values
	}
}

extension IdentityItemData {
	var fullName: String { [firstName, middleName, lastName].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " ") }
}

extension Address {
	/// As it stands on a letter.
	var lines: [String] {
		[street, [zip, city].filter { !$0.isEmpty }.joined(separator: " "), [state, country].filter { !$0.isEmpty }.joined(separator: ", ")]
			.filter { !$0.isEmpty }
	}
}

extension PhoneNumber {
	/// The kinds are stored in English. Whatever somebody wrote themselves stays.
	var word: String {
		switch label {
		case "": String(localized: .itemValuePhone)
		case "Mobile": String(localized: .vaultsDetailItemsFormIdentityPhoneTypeMobile)
		case "Home": String(localized: .vaultsDetailItemsFormIdentityPhoneTypeHome)
		case "Work": String(localized: .vaultsDetailItemsFormIdentityPhoneTypeWork)
		case "Other": String(localized: .vaultsDetailItemsFormIdentityPhoneTypeOther)
		default: label
		}
	}
}

/// "14. Mai 1984" for what is stored as "1984-05-14". Whatever an import brought along stays as it is.
func birthday(_ stored: String) -> String {
	let format = Date.ISO8601FormatStyle(timeZone: .gmt).year().month().day()
	guard let date = try? Date(stored, strategy: format) else { return stored }
	var shown = Date.FormatStyle(date: .long, time: .omitted)
	shown.timeZone = .gmt
	return date.formatted(shown)
}

/// "12. Oktober 2026" for a moment as Core writes it.
func longDate(_ moment: String) -> String {
	Bittery.moment(moment)?.formatted(date: .long, time: .omitted) ?? ""
}
