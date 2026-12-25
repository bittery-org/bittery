import AuthenticationServices

/// What iOS shows above the keyboard: a website, a user name, and an ID that means nothing outside of Bittery. Only after
/// somebody has said yes, and never a password, a code or a title.
struct Suggestion: Hashable, Sendable {
	enum Kind: Hashable, Sendable {
		case password, code
		/// Both are what the website has got, too.
		case passkey(credentialId: Data, userHandle: Data)
	}

	let kind: Kind
	let website: String
	let userName: String
	let record: String

	/// Core says which ones there are.
	init?(_ suggestion: LoginSuggestion, accountId: String) {
		func record(_ itemId: String) -> String { Suggested(accountId: accountId, itemId: itemId).record }
		switch suggestion {
		case .password(let itemId, let userName, let website): self.init(kind: .password, website: website, userName: userName, record: record(itemId))
		case .oneTimeCode(let itemId, let userName, let website): self.init(kind: .code, website: website, userName: userName, record: record(itemId))
		case .passkey(let credentialId, let itemId, let rpId, let userHandle, let userName):
			guard let id = Data(base64url: credentialId), let user = Data(base64url: userHandle) else { return nil }
			self.init(kind: .passkey(credentialId: id, userHandle: user), website: rpId, userName: userName, record: record(itemId))
		}
	}

	init(kind: Kind, website: String, userName: String, record: String) {
		(self.kind, self.website, self.userName, self.record) = (kind, website, userName, record)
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

	/// What the Account has now. Without an answer everything stays, because a Lock takes nothing away.
	func follow(_ accountId: String, _ core: any CoreClient) async {
		guard isWanted() else { return await store.empty() }
		guard case .succeeded(.loginSuggestions(let suggestions)) = await core.request(.readLoginSuggestions(accountId: accountId)) else { return }
		await show(Set(suggestions.compactMap { Suggestion($0, accountId: accountId) }), of: accountId)
	}

	/// Others keep what is theirs.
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
		switch identity {
		case let identity as ASPasskeyCredentialIdentity:
			self.init(
				kind: .passkey(credentialId: identity.credentialID, userHandle: identity.userHandle), website: identity.relyingPartyIdentifier,
				userName: identity.userName, record: record)
		case is ASOneTimeCodeCredentialIdentity:
			self.init(kind: .code, website: identity.serviceIdentifier.identifier, userName: identity.user, record: record)
		default: self.init(kind: .password, website: identity.serviceIdentifier.identifier, userName: identity.user, record: record)
		}
	}

	fileprivate var identity: any ASCredentialIdentity {
		let service = ASCredentialServiceIdentifier(identifier: website, type: .domain)
		return switch kind {
		case .password: ASPasswordCredentialIdentity(serviceIdentifier: service, user: userName, recordIdentifier: record)
		case .code: ASOneTimeCodeCredentialIdentity(serviceIdentifier: service, label: userName, recordIdentifier: record)
		case .passkey(let credentialId, let userHandle):
			ASPasskeyCredentialIdentity(
				relyingPartyIdentifier: website, userName: userName, credentialID: credentialId, userHandle: userHandle, recordIdentifier: record)
		}
	}
}
