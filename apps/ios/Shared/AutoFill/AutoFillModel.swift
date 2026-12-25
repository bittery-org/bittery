import Foundation

/// A Login, a passkey or a place for a new one, that somebody can choose.
struct Offer: Identifiable, Hashable {
	enum Kind: Hashable { case login(address: String), passkey(credentialId: String), place(PasskeyPlace) }

	let kind: Kind
	/// Codes can also be in an Item of their own.
	var category = ItemCategory.login
	let accountId: String
	let itemId: String?
	let title: String
	let userName: String
	let vaultId: String
	let vaultName: String
	/// The address that was saved, if it is not the one that is open.
	var savedFor: String?
	/// Nobody knows whether it belongs here, so somebody says it each time.
	var isUncertain = false
	/// Saved for an encrypted page, and this one is not.
	var losesEncryption = false

	var id: String { "\(accountId)/\(itemId ?? vaultId)/\(kind)" }
	/// A new passkey can come to a Login that is here, or into a Vault.
	var isNewLogin: Bool { if case .place(.newLogin) = kind { true } else { false } }
}

/// Whether a Login belongs to the page from now on. The answer for the page waits meanwhile.
struct Joining {
	let offer: Offer
	let address: String
	let vaultName: String
	/// Everybody who sees the Login gets the address, too.
	let otherPeople: Int
	fileprivate let answer: Answer
}

/// From the first word to the answer. The process lives for one answer, and so does everything in here.
@MainActor @Observable
final class AutoFillModel {
	enum Stage: Equatable {
		case loading
		/// Nobody has signed in on this Device. The app does that.
		case nobody
		case locked(AccountStatus)
		case open(AccountStatus)
		case stopped(LocalizedStringResource)
	}

	private(set) var stage = Stage.loading
	private(set) var offers: [Offer] = []
	/// What somebody looks for when nothing fits, or something else than what fits.
	var query = "" { didSet { if query.isEmpty { found = [] } } }
	private(set) var found: [Offer] = []
	/// A Login that does not belong to the page. Somebody sees both addresses first.
	var foreign: Offer? { didSet { if foreign != nil { askedAt = .now } } }
	/// It fits, but whoever listens on the way could read it.
	var readable: Offer? { didSet { if readable != nil { askedAt = .now } } }
	/// Nothing fits, and the page has an address that looks like the one of this Login.
	private(set) var similar: SimilarLogin?
	private(set) var joining: Joining? { didSet { if joining != nil { askedAt = .now } } }
	/// Somebody types the master password now, and wants a face or a finger to do it from the next time on.
	var wantsBiometrics = false
	private(set) var isWorking = false
	private(set) var problem: LocalizedStringResource?
	/// iOS has named a page at home without its port. Core then says of no Login that it fits.
	private(set) var isPortOpen = false
	/// The website wants to know that somebody is there, and the unlock is too long ago.
	private(set) var asksAgain = false
	let asked: Asked
	let core: any CoreClient
	private let suggested: Suggested?
	/// What iOS shows above the keyboard must not outlive what this process finds out.
	private let suggestions: Suggestions?
	private var following: Task<Void, Never>?
	/// One question can take the place of another below a finger that taps twice. So a new one hears no yes yet.
	private var askedAt = ContinuousClock.now
	private let patience: Duration
	/// Counts up when the page has to look at the Accounts anew.
	private(set) var rounds = 0
	private let activeId: String?
	private let onAnswer: (Answer) -> Void

	init(
		core: any CoreClient, asked: Asked, suggested: Suggested? = nil, suggestions: Suggestions? = nil, patience: Duration = .milliseconds(500),
		activeId: String?, onAnswer: @escaping (Answer) -> Void
	) {
		(self.core, self.asked, self.suggested, self.suggestions) = (core, asked, suggested, suggestions)
		(self.patience, self.activeId, self.onAnswer) = (patience, activeId, onAnswer)
	}

	/// What is open in the page or app, as somebody reads it.
	var website: String? {
		switch asked {
		case .password(let websites), .code(let websites): websites.first.map(hostOf)
		case .passkey(let passkey, _): passkey.rpId
		case .newPasskey(let passkey): passkey.rpId
		}
	}

	/// Whoever is in the same network can read what goes to this page.
	var isPageReadable: Bool {
		guard let address = websites.first, address.hasPrefix("http://") else { return false }
		return !["localhost", "127.0.0.1", "[::1]"].contains(hostOf(address).split(separator: ":").first.map(String.init) ?? "")
	}

	var accounts: [AccountStatus] = []

	private var hearsYes: Bool { ContinuousClock.now - askedAt >= patience }

	/// What is open here closes after the same time as in the app, and then somebody unlocks again.
	func watch() async {
		await open()
		var openIds: Set<String> = []
		do {
			for try await projection in core.observe(.runtimeStatus(accountId: nil)) {
				guard case .runtimeStatus(let status)? = projection else { continue }
				let before = openIds
				openIds = Set(status.accounts.filter { $0.access == .unlocked }.map(\.accountId))
				guard case .open(let account) = stage, before.contains(account.accountId), !openIds.contains(account.accountId),
					let now = status.accounts.first(where: { $0.accountId == account.accountId })
				else { continue }
				close(now)
			}
		} catch {}
	}

	/// Core answers with what this Device knew last, and may hear a little later that a Vault stays at home. Then what
	/// is in it leaves this page, too, and what iOS shows above the keyboard.
	func followVaults() async {
		guard case .open(let account) = stage else { return }
		do {
			for try await projection in core.observe(.itemPlaces(accountId: account.accountId)) {
				guard case .itemPlaces? = projection, case .open = stage else { continue }
				follow { [core] in await $0.follow(account.accountId, core) }
				await find()
				await search()
				let ids = Set((offers + found).map(\.id))
				if let asked = foreign ?? readable, !ids.contains(asked.id), !isWorking { (foreign, readable) = (nil, nil) }
			}
		} catch {}
	}

	/// The Account that is open.
	var openId: String? { if case .open(let account) = stage { account.accountId } else { nil } }

	private func close(_ account: AccountStatus) {
		(offers, found, similar, foreign, readable, joining, query, problem) = ([], [], nil, nil, nil, nil, "", nil)
		stage = account.access == .signedOut ? .nobody : .locked(account)
	}

	/// iOS stops this process with the answer.
	func finish() async { await following?.value }

	func open() async {
		do {
			for try await projection in core.observe(.runtimeStatus(accountId: nil)) {
				guard case .runtimeStatus(let status)? = projection else { continue }
				accounts = status.accounts.filter { $0.access != .signedOut }
				follow { [accounts] in await $0.forget(allBut: Set(accounts.map(\.accountId))) }
				guard let account = accounts.active(suggested?.accountId ?? activeId) else { stage = .nobody; break }
				if account.access == .unlocked, !asksAgain { break }
				stage = .locked(account)
				break
			}
		} catch {
			stage = .stopped(.outsideStoppedTitle)
		}
	}

	/// After a face, a finger or the master password. Never before.
	func opened(_ account: AccountStatus) async {
		(stage, asksAgain) = (.open(account), false)
		// That is for the next time. If the system makes no key, this answer comes all the same.
		if wantsBiometrics { _ = await core.request(.setBiometricEnabled(accountId: account.accountId, enabled: true)) }
		await find()
		follow { [core] in await $0.follow(account.accountId, core) }
		guard let suggested else { return }
		// Somebody has chosen above the keyboard already.
		if let offer = offers.first(where: { $0.itemId == suggested.itemId && $0.accountId == suggested.accountId }) { await pick(offer) }
	}

	private func follow(_ change: @escaping @Sendable (Suggestions) async -> Void) {
		guard let suggestions else { return }
		let before = following
		following = Task {
			await before?.value
			await change(suggestions)
		}
	}

	/// Somebody has touched it. What speaks against it comes first.
	func pick(_ offer: Offer) async {
		if offer.isUncertain { foreign = offer } else if offer.losesEncryption { readable = offer } else { await choose(offer) }
	}

	private func find() async {
		(isPortOpen, similar) = (false, nil)
		switch asked {
		case .password(let websites), .code(let websites): offers = await logins(for: websites)
		case .passkey(let passkey, let websites):
			let request = RuntimeRequest.findPhonePasskeys(allowed: passkey.allowed.map(\.base64url), caller: .system, rpId: passkey.rpId)
			offers = await choices(request) + logins(for: websites)
		case .newPasskey(let passkey):
			offers = await choices(.findPhonePasskeyPlaces(caller: .system, rpId: passkey.rpId, userName: passkey.userName))
		}
	}

	private func logins(for websites: [String]) async -> [Offer] {
		var found: [Offer] = []
		for website in websites {
			guard case .succeeded(.loginsFound(let logins)) = await core.request(.findLogins(address: website)) else { continue }
			isPortOpen = isPortOpen || logins.isPortOpen
			similar = similar ?? logins.similar
			for login in logins.logins + logins.sameHost where !found.contains(where: { $0.itemId == login.itemId && $0.accountId == login.accountId }) {
				found.append(
					Offer(
						kind: .login(address: website), accountId: login.accountId, itemId: login.itemId, title: login.title, userName: login.userName,
						vaultId: login.vaultId, vaultName: login.vaultName, savedFor: login.isExact ? nil : hostOf(login.address),
						isUncertain: logins.sameHost.contains(login), losesEncryption: login.losesEncryption))
			}
		}
		return found
	}

	private func choices(_ request: RuntimeRequest) async -> [Offer] {
		guard case .succeeded(.passkeyChoices(let choices)) = await core.request(request) else { return [] }
		return choices.map { choice in
			let kind: Offer.Kind =
				if let credentialId = choice.credentialId { .passkey(credentialId: credentialId) }
				else if let itemId = choice.itemId { .place(.login(itemId: itemId)) }
				else { .place(.newLogin(vaultId: choice.vaultId)) }
			return Offer(
				kind: kind, accountId: choice.accountId, itemId: choice.itemId, title: choice.title, userName: choice.userName, vaultId: choice.vaultId,
				vaultName: choice.vaultName)
		}
	}

	/// Among all Logins of the Account. None of these belongs to the page as far as Bittery knows.
	func search() async {
		let asked = query.trimmingCharacters(in: .whitespacesAndNewlines)
		guard !asked.isEmpty, case .open(let account) = stage else { return }
		let request = RuntimeRequest.searchItems(accountId: account.accountId, query: asked, vaultId: nil)
		guard case .succeeded(.itemsFound(let result)) = await core.request(request), !Task.isCancelled else { return }
		let step: ItemStep = wantsCode ? .code : .password
		let logins = (result.here + result.elsewhere).map(\.item).filter { $0.steps.contains(step) }
		found = logins.map { login in
			let userName = if case .text(let name)? = login.detail { name } else { "" }
			return Offer(
				kind: .login(address: Self.unknown), category: login.category, accountId: account.accountId, itemId: login.itemId, title: login.title, userName: userName,
				vaultId: login.vaultId, vaultName: "", savedFor: login.website ?? "")
		}
	}

	private var wantsCode: Bool { if case .code = asked { true } else { false } }

	/// An app that has proved no website has no address. This one belongs to nobody, so nothing ever fits to it.
	private static let unknown = "https://app.invalid"

	private var websites: [String] {
		switch asked {
		case .password(let websites), .code(let websites), .passkey(_, let websites): websites
		case .newPasskey: []
		}
	}

	/// Somebody knows that others can read it, and wants it all the same.
	func chooseReadable() async {
		guard let offer = readable, hearsYes else { return }
		await choose(offer)
		readable = nil
	}

	/// Somebody has seen both addresses, and wants it all the same.
	func chooseForeign() async {
		guard let offer = foreign, hearsYes else { return }
		await choose(offer, isForeign: true)
		foreign = nil
	}

	func choose(_ offer: Offer, isForeign: Bool = false) async {
		if isWorking { return }
		(isWorking, problem) = (true, nil)
		defer { isWorking = false }
		switch offer.kind {
		case .login(let address): await fill(offer, address == Self.unknown ? websites.first ?? address : address, isForeign)
		case .passkey(let credentialId): await signIn(offer, credentialId)
		case .place(let place): await create(offer, place)
		}
	}

	func cancel() { onAnswer(.cancelled) }

	private func fill(_ offer: Offer, _ address: String, _ isForeign: Bool) async {
		guard let itemId = offer.itemId else { return }
		let request = RuntimeRequest.fillIn(
			accountId: offer.accountId, address: address, isForeign: isForeign, itemId: itemId, place: nil,
			wanted: wantsCode ? [.oneTimeCode] : [.userName, .password])
		guard case .filledIn(_, let values)? = await answer(to: request) else { return }
		let texts = Dictionary(values.map { ($0.value, $0.text) }) { first, _ in first }
		if wantsCode {
			guard let code = texts[.oneTimeCode] else { return problem = .autofillNoCode(title: offer.title) }
			onAnswer(.code(code))
		} else {
			guard let password = texts[.password] else { return problem = .autofillNoPassword(title: offer.title) }
			let answer = Answer.password(userName: texts[.userName] ?? "", password: password)
			// An app that has proved no website has no address that a Login could keep, and one without its port counts for too much.
			if isForeign, !isPortOpen, let address = websites.first, let vault = await vault(of: offer), vault.role != .readOnly {
				let others = vault.members.filter { !$0.isYou }.count
				joining = Joining(offer: offer, address: address, vaultName: vault.name, otherPeople: others, answer: answer)
			} else {
				onAnswer(answer)
			}
		}
	}

	private func vault(of offer: Offer) async -> VaultProjection? {
		do {
			for try await projection in core.observe(.itemPlaces(accountId: offer.accountId)) {
				guard case .itemPlaces(let places)? = projection else { return nil }
				return places.vaults.first { $0.vaultId == offer.vaultId }
			}
		} catch {}
		return nil
	}

	/// The page gets its answer either way, also if the address could not be kept.
	func join(_ belongs: Bool) async {
		guard let joining, !isWorking, !belongs || hearsYes else { return }
		isWorking = true
		defer { isWorking = false }
		if belongs, let itemId = joining.offer.itemId {
			_ = await core.request(.setLoginAddress(accountId: joining.offer.accountId, address: joining.address, belongs: true, itemId: itemId))
		}
		self.joining = nil
		onAnswer(joining.answer)
	}

	private func signIn(_ offer: Offer, _ credentialId: String) async {
		guard case .passkey(let passkey, _) = asked, let itemId = offer.itemId else { return }
		let use = PhonePasskeyUse(
			caller: .system, challenge: "", clientDataHash: passkey.clientDataHash.base64url, credentialId: credentialId, itemId: itemId,
			needsPerson: passkey.needsPerson, rpId: passkey.rpId)
		switch await answer(to: .usePhonePasskey(accountId: offer.accountId, passkey: use)) {
		case .passkeyUsed(let assertion)?:
			guard let id = Data(base64url: assertion.credentialId), let user = Data(base64url: assertion.userHandle),
				let data = Data(base64url: assertion.authenticatorData), let signature = Data(base64url: assertion.signature)
			else { return problem = .mobileErrorUnexpected }
			onAnswer(.signedIn(PasskeyAnswer(credentialId: id, userHandle: user, authenticatorData: data, signature: signature)))
		case .personRequired?: await askAgain()
		default: break
		}
	}

	private func create(_ offer: Offer, _ place: PasskeyPlace) async {
		guard case .newPasskey(let passkey) = asked else { return }
		let new = NewPhonePasskey(
			caller: .system, challenge: "", clientDataHash: passkey.clientDataHash.base64url, excluded: passkey.excluded.map(\.base64url),
			needsPerson: passkey.needsPerson, place: place, rpId: passkey.rpId, rpName: passkey.rpId, userDisplayName: passkey.userName,
			userId: passkey.userId.base64url, userName: passkey.userName)
		switch await answer(to: .createPhonePasskey(accountId: offer.accountId, passkey: new)) {
		case .passkeyCreated(let created)?:
			guard let id = Data(base64url: created.credentialId), let object = Data(base64url: created.attestationObject)
			else { return problem = .mobileErrorUnexpected }
			onAnswer(.created(NewPasskeyAnswer(credentialId: id, attestationObject: object)))
		case .passkeyExists?: onAnswer(.exists)
		case .personRequired?: await askAgain()
		default: break
		}
	}

	private func askAgain() async {
		asksAgain = true
		// A new Core begins locked.
		await core.shutdown()
		await open()
		rounds += 1
	}

	private func answer(to request: RuntimeRequest) async -> RuntimeResponse? {
		switch await core.request(request) {
		case .succeeded(let answer): return answer
		case .failed(let error):
			if error.code == .accountLocked, case .open(var account) = stage {
				account.access = .locked
				close(account)
			} else { problem = error.code.text }
			return nil
		}
	}
}

extension Data {
	var base64url: String {
		base64EncodedString().replacing("+", with: "-").replacing("/", with: "_").replacing("=", with: "")
	}

	init?(base64url text: String) {
		let plain = text.replacing("-", with: "+").replacing("_", with: "/").replacing("=", with: "")
		self.init(base64Encoded: plain + String(repeating: "=", count: (4 - plain.count % 4) % 4))
	}
}
