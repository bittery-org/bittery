import AuthenticationServices

/// What iOS shows above the keyboard: a website, a user name, and an ID that means nothing outside of Bittery. Only after
/// somebody has said yes, and never a password, a code or a title.
struct Suggestion: Codable, Hashable, Sendable {
	enum Kind: Codable, Hashable, Sendable {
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
	/// Nothing else is there afterwards. Fails while iOS is busy with it.
	func replace(with suggestions: Set<Suggestion>) async throws
}

/// What iOS has got. It does not say so itself: whoever asks it for the list hears that there is nothing.
struct SuggestedBefore: Codable, Equatable, Sendable {
	var suggestions: Set<Suggestion> = []
	/// The Accounts whose suggestions leave out already what Travel mode hides.
	var travelling: Set<String> = []
}

protocol SuggestionMemory: Sendable {
	func read() -> SuggestedBefore
	func write(_ given: SuggestedBefore)
}

/// Both processes write here: the app while an Account is open, and the extension after each unlock. Each of them
/// writes one change after the other. An actor alone would let the next one in wherever this one waits.
actor Suggestions {
	static let shared = Suggestions(store: AppleSuggestionStore(), memory: SealedSuggestions()) { Home.suggests == true }
	/// For the extension. iOS has just started it, so it still has what it got, and somebody waits for an answer.
	static let beside = Suggestions(store: AppleSuggestionStore(), memory: SealedSuggestions(), isSure: true) { Home.suggests == true }
	private static let tries = 5
	private let store: any SuggestionStore
	private let memory: any SuggestionMemory
	private let isWanted: @Sendable () -> Bool
	private let pause: Duration
	private var turn: Task<Void, Never>?
	/// Whether iOS still has what Bittery remembers. After a start nobody knows it.
	private var isSure: Bool

	init(store: any SuggestionStore, memory: any SuggestionMemory, isSure: Bool = false, pause: Duration = .milliseconds(200), isWanted: @escaping @Sendable () -> Bool) {
		(self.store, self.memory, self.isSure, self.pause, self.isWanted) = (store, memory, isSure, pause, isWanted)
	}

	/// What the Account has now. Others keep what is theirs. Without an answer everything stays, because a Lock takes
	/// nothing away.
	func follow(_ accountId: String, _ core: any CoreClient) async {
		await change { [isWanted] known in
			guard isWanted() else { return SuggestedBefore() }
			guard case .succeeded(.loginSuggestions(let suggestions)) = await core.request(.readLoginSuggestions(accountId: accountId)) else { return known }
			var next = known
			next.suggestions = known.suggestions.filter { !$0.isOf(accountId) }.union(suggestions.compactMap { Suggestion($0, accountId: accountId) })
			if await core.isTravelling(accountId) { next.travelling.insert(accountId) } else { next.travelling.remove(accountId) }
			return next
		}
	}

	/// The Account is locked, so nobody can say which of them belong to a Vault that has gone. They come back with the
	/// next unlock.
	func noteTravelWhileLocked(_ accountId: String) async {
		await change { known in
			var next = known
			if next.travelling.insert(accountId).inserted { next.suggestions = known.suggestions.filter { !$0.isOf(accountId) } }
			return next
		}
	}

	/// After a Sign out.
	func forget(allBut accountIds: Set<String>) async {
		await change { known in
			SuggestedBefore(
				suggestions: known.suggestions.filter { suggestion in accountIds.contains { suggestion.isOf($0) } },
				travelling: known.travelling.intersection(accountIds))
		}
	}

	func empty() async { await change { _ in SuggestedBefore() } }

	private func change(_ next: @escaping @Sendable (SuggestedBefore) async -> SuggestedBefore) async {
		let before = turn
		let mine = Task {
			await before?.value
			await write(next)
		}
		turn = mine
		await mine.value
	}

	private func write(_ next: @Sendable (SuggestedBefore) async -> SuggestedBefore) async {
		guard await store.isOn() else {
			// iOS forgets them when somebody turns Bittery off there.
			isSure = false
			return memory.write(SuggestedBefore())
		}
		let known = memory.read()
		let wanted = await next(known)
		if wanted != known { memory.write(wanted) }
		if wanted.suggestions == known.suggestions, isSure { return }
		isSure = false
		for attempt in 1...Self.tries {
			do {
				try await store.replace(with: wanted.suggestions)
				return isSure = true
			} catch {
				if attempt < Self.tries { try? await Task.sleep(for: pause * attempt) }
			}
		}
	}
}

extension CoreClient {
	/// The first answer counts, also if it is none. Whatever comes next waits for this.
	fileprivate func isTravelling(_ accountId: String) async -> Bool {
		do {
			for try await projection in observe(.travelMode(accountId: accountId)) {
				guard case .travelMode(let mode)? = projection else { return false }
				return mode.isOn
			}
		} catch {}
		return false
	}
}

struct AppleSuggestionStore: SuggestionStore {
	private var store: ASCredentialIdentityStore { .shared }

	func isOn() async -> Bool { await store.state().isEnabled }

	func replace(with suggestions: Set<Suggestion>) async throws {
		if suggestions.isEmpty { try await store.removeAllCredentialIdentities() }
		else { try await store.replaceCredentialIdentities(suggestions.map(\.identity)) }
	}
}

/// Beside the databases, sealed with the key of the Device. What cannot be read counts as nothing: then each Account
/// brings its own again when it opens.
struct SealedSuggestions: SuggestionMemory {
	var keys = AppleDeviceKeys()
	var file = DataFolder.url.appending(path: "suggestions", directoryHint: .notDirectory)

	func read() -> SuggestedBefore {
		guard let sealed = try? Data(contentsOf: file), let plain = try? keys.unseal(sealed: sealed),
			let given = try? JSONDecoder().decode(SuggestedBefore.self, from: plain)
		else { return SuggestedBefore() }
		return given
	}

	func write(_ given: SuggestedBefore) {
		if given == SuggestedBefore() {
			try? FileManager.default.removeItem(at: file)
			return
		}
		guard let plain = try? JSONEncoder().encode(given), let sealed = try? keys.seal(plain: plain) else { return }
		try? sealed.write(to: file, options: [.atomic, .completeFileProtection])
	}
}

extension Suggestion {
	fileprivate func isOf(_ accountId: String) -> Bool { Suggested(record: record)?.accountId == accountId }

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
