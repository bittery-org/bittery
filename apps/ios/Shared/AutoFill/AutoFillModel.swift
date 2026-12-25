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
	var foreign: Offer?
	private(set) var joining: Joining?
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
	private let activeId: String?
	private let onAnswer: (Answer) -> Void

	init(core: any CoreClient, asked: Asked, suggested: Suggested? = nil, activeId: String?, onAnswer: @escaping (Answer) -> Void) {
		(self.core, self.asked, self.suggested, self.activeId, self.onAnswer) = (core, asked, suggested, activeId, onAnswer)
	}

	/// What is open in the page or app, as somebody reads it.
	var website: String? {
		switch asked {
		case .password(let websites), .code(let websites): websites.first.map(hostOf)
		case .passkey(let passkey, _): passkey.rpId
		case .newPasskey(let passkey): passkey.rpId
		}
	}

	var accounts: [AccountStatus] = []

	func open() async {
		do {
			for try await projection in core.observe(.runtimeStatus(accountId: nil)) {
				guard case .runtimeStatus(let status)? = projection else { continue }
				accounts = status.accounts.filter { $0.access != .signedOut }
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
		guard let suggested else { return }
		// Somebody has chosen above the keyboard already.
		if let offer = offers.first(where: { $0.itemId == suggested.itemId && $0.accountId == suggested.accountId }) { return await choose(offer) }
	}

	private func find() async {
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
			for login in logins.logins + logins.sameHost where !found.contains(where: { $0.itemId == login.itemId && $0.accountId == login.accountId }) {
				found.append(
					Offer(
						kind: .login(address: website), accountId: login.accountId, itemId: login.itemId, title: login.title, userName: login.userName,
						vaultId: login.vaultId, vaultName: login.vaultName, savedFor: login.isExact ? nil : hostOf(login.address),
						isUncertain: logins.sameHost.contains(login)))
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

	/// Somebody has seen both addresses, and wants it all the same.
	func chooseForeign() async {
		guard let offer = foreign else { return }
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
		guard let joining, !isWorking else { return }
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
	}

	private func answer(to request: RuntimeRequest) async -> RuntimeResponse? {
		switch await core.request(request) {
		case .succeeded(let answer): return answer
		case .failed(let error):
			problem = error.code.text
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
