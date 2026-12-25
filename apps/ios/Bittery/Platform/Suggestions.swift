import AuthenticationServices

/// What iOS shows above the keyboard: a website, a user name, and an ID that means nothing outside of Bittery. Only after
/// somebody has said yes, and never a password, a code or a title.
struct Suggestion: Hashable, Sendable {
	enum Kind: Sendable { case password, code }

	let kind: Kind
	let website: String
	let userName: String
	let record: String

	/// The Logins of one Account that belong to a website.
	static func of(_ items: [ListedItem], accountId: String) -> Set<Suggestion> {
		Set(
			items.flatMap { item -> [Suggestion] in
				guard item.category == .login, item.deletedAt == nil, let website = item.website else { return [] }
				let userName = if case .text(let name)? = item.detail { name } else { "" }
				let record = Suggested(accountId: accountId, itemId: item.itemId).record
				let kinds: [Kind] = (item.steps.contains(.password) ? [.password] : []) + (item.steps.contains(.code) ? [.code] : [])
				return kinds.map { Suggestion(kind: $0, website: website, userName: userName, record: record) }
			})
	}
}

/// The place where iOS keeps them. It shows them while Bittery is locked, and that is what they are for.
protocol SuggestionStore: Sendable {
	func isOn() async -> Bool
	func known() async -> Set<Suggestion>
	func add(_ suggestions: Set<Suggestion>) async
	func remove(_ suggestions: Set<Suggestion>) async
	func empty() async
}

/// One after the other, because each step looks at what the one before has left.
actor Suggestions {
	static let shared = Suggestions(store: AppleSuggestionStore()) { Home.suggests == true }
	private let store: any SuggestionStore
	private let isWanted: @Sendable () -> Bool

	init(store: any SuggestionStore, isWanted: @escaping @Sendable () -> Bool) { (self.store, self.isWanted) = (store, isWanted) }

	/// What the Account has now. Others keep what is theirs.
	func show(_ wanted: Set<Suggestion>, of accountId: String) async {
		guard isWanted() else { return await store.empty() }
		guard await store.isOn() else { return }
		let known = await store.known().filter { Suggested(record: $0.record)?.accountId == accountId }
		await store.remove(known.subtracting(wanted))
		await store.add(wanted.subtracting(known))
	}

	/// After a Sign out, and before the first Vault goes on a journey.
	func forget(allBut accountIds: Set<String>) async {
		let gone = await store.known().filter { suggestion in Suggested(record: suggestion.record).map { !accountIds.contains($0.accountId) } ?? true }
		await store.remove(gone)
	}

	func empty() async { await store.empty() }
}

private struct AppleSuggestionStore: SuggestionStore {
	private var store: ASCredentialIdentityStore { .shared }

	func isOn() async -> Bool { await store.state().isEnabled }

	func known() async -> Set<Suggestion> {
		Set(await store.credentialIdentities(forService: nil, credentialIdentityTypes: []).compactMap(Suggestion.init))
	}

	func add(_ suggestions: Set<Suggestion>) async {
		if !suggestions.isEmpty { try? await store.saveCredentialIdentities(suggestions.map(\.identity)) }
	}

	func remove(_ suggestions: Set<Suggestion>) async {
		if !suggestions.isEmpty { try? await store.removeCredentialIdentities(suggestions.map(\.identity)) }
	}

	func empty() async { try? await store.removeAllCredentialIdentities() }
}

extension Suggestion {
	fileprivate init?(_ identity: any ASCredentialIdentity) {
		guard let record = identity.recordIdentifier else { return nil }
		self.init(
			kind: identity is ASOneTimeCodeCredentialIdentity ? .code : .password, website: identity.serviceIdentifier.identifier, userName: identity.user,
			record: record)
	}

	fileprivate var identity: any ASCredentialIdentity {
		let service = ASCredentialServiceIdentifier(identifier: website, type: .domain)
		return switch kind {
		case .password: ASPasswordCredentialIdentity(serviceIdentifier: service, user: userName, recordIdentifier: record)
		case .code: ASOneTimeCodeCredentialIdentity(serviceIdentifier: service, label: userName, recordIdentifier: record)
		}
	}
}
