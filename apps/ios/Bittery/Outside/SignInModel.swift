import Foundation

/// A new iPhone: where the Server is, and then three short questions.
enum SignInStep: Int, CaseIterable { case server, email, secretKey, password }

/// What of a kit does not fit the sign-in, and its key.
struct OtherKit: Equatable {
	let key: String
	let email: String?
	let server: String?
}

@MainActor @Observable
final class SignInModel {
	var address: String {
		didSet {
			if address != oldValue {
				(problem, needsConsent, allowsPlainHttp, addressFromCode) = (nil, false, false, nil)
				(needsKeyConfirmation, confirmsKey) = (false, false)
			}
		}
	}
	private(set) var needsKeyConfirmation = false
	var confirmsKey = false
	/// The whole address from a code or kit. The page shows only its host.
	private var addressFromCode: String?
	var email: String { didSet { corrected(oldValue, email) } }
	/// Both only here, and only until this page is left.
	var secretKey = "" { didSet { corrected(oldValue, secretKey) } }
	var masterPassword = "" { didSet { corrected(oldValue, masterPassword) } }

	/// The steps after the first one.
	var steps: [SignInStep] = [] { didSet { if steps != oldValue { problem = nil } } }
	private(set) var isWorking = false
	private(set) var problem: LocalizedStringResource?
	/// The way to the Server is not encrypted, and the person has to agree.
	private(set) var needsConsent = false
	var allowsPlainHttp = false
	/// With its secret part, so it goes to Core and to no page.
	private var serverUrl: String?
	private var sendsMail: Bool?
	/// What a page may show of it.
	var serverHost: String { hostOf(serverUrl ?? "") }
	/// How the Secret Key begins. Whoever has two kits sees which one is meant.
	private(set) var keyBegins: String?
	/// A kit that names another Server or address than the person did. It waits for an answer.
	var otherKit: OtherKit?

	private let core: any CoreClient
	private let onSignedIn: (String) -> Void

	/// `known` is an Account that is here and only needs its Secret Key again, or the new address of its Server.
	init(
		core: any CoreClient, known: AccountDisplayIdentity?, needsAddress: Bool = false, onSignedIn: @escaping (String) -> Void
	) {
		(self.core, self.onSignedIn) = (core, onSignedIn)
		address = known.map { hostOf($0.serverUrl) } ?? ""
		if needsAddress { problem = .closedRefused }
		email = known?.email ?? ""
	}

	var writtenEmail: String { email.trimmingCharacters(in: .whitespacesAndNewlines) }

	var forgotten: Forgotten { Forgotten(serverUrl: serverUrl ?? "", email: writtenEmail, allowsPlainHttp: allowsPlainHttp, sendsMail: sendsMail) }

	func next() async {
		if isWorking { return }
		switch steps.last ?? .server {
		case .server: await work(findServer)
		case .email: await takeEmail()
		case .secretKey: takeSecretKey()
		case .password: await signIn()
		}
	}

	func back() { if !isWorking, !steps.isEmpty { steps.removeLast() } }

	/// From the camera. Answers whether the text is a kit.
	func readCode(_ text: String) async -> Bool {
		guard case .succeeded(.emergencyKitRead(let kit?)) = await core.request(.readEmergencyKit(text: text)) else { return false }
		take(kit)
		return true
	}

	func readFile(_ file: URL) async {
		await work {
			guard let text = await KitFile.text(in: file), await readCode(text) else { return problem = .kitReadNoKit }
		}
	}

	/// The first page needs only the address of the kit. Its keys are asked for later, and nothing of them stays.
	func readAddress(in file: URL) async {
		await work {
			guard let text = await KitFile.text(in: file), await findServer(inCode: text) else { return problem = .kitReadNoKit }
		}
	}

	/// The server code or the code of an Emergency Kit.
	func readAddress(ofCode text: String) async -> Bool {
		var hasAddress = false
		await work { hasAddress = await findServer(inCode: text) }
		return hasAddress
	}

	private func findServer(inCode text: String) async -> Bool {
		guard case .succeeded(.serverCodeRead(let server?)) = await core.request(.readServerCode(text: text)) else { return false }
		address = hostOf(server)
		(needsKeyConfirmation, confirmsKey) = (false, false)
		addressFromCode = server
		await findServer()
		return true
	}

	func useOtherKit() {
		if let otherKit { secretKey = otherKit.key }
		otherKit = nil
	}

	/// The other key on the sheet is not kept.
	private func take(_ kit: EmergencyKit) {
		guard let key = kit.secretKey else { return problem = .kitReadNoSecret }
		let here = hostOf(serverUrl ?? "")
		let other = OtherKit(
			key: key,
			email: kit.email == writtenEmail.lowercased() ? nil : kit.email,
			server: hostOf(kit.serverUrl) == here ? nil : hostOf(kit.serverUrl))
		if other.email == nil, other.server == nil { secretKey = key } else { otherKit = other }
	}

	private func findServer() async {
		let target = addressFromCode ?? address
		let request: RuntimeRequest = needsKeyConfirmation && confirmsKey
			? .confirmServerKey(address: target)
			: .findServer(address: target, insecureTransportConfirmed: allowsPlainHttp)
		let answer = await core.request(request)
		guard target == (addressFromCode ?? address) else { return }
		switch answer {
		case .failed(let error): problem = error.text
		case .succeeded(.serverSearched(.found(let sendsMail, let url))):
			(self.sendsMail, serverUrl) = (sendsMail, url)
			steps.append(.email)
		case .succeeded(.serverSearched(.notEncrypted)): needsConsent = true
		case .succeeded(.serverSearched(.keyChanged)): (needsKeyConfirmation, confirmsKey) = (true, false)
		case .succeeded(.serverSearched(.closed(let hasSecret))):
			problem = hasSecret ? .closedRefused : address.contains("#") ? .closedCutOff : .closedPartMissing
		case .succeeded(.serverSearched(.silent)): problem = .mobileServerSilent
		case .succeeded: problem = .serverStepNobody
		}
	}

	private func takeEmail() async {
		guard isEmail(writtenEmail) else { return problem = .signInEmailInvalid }
		steps.append(.secretKey)
		keyBegins = nil
		// It only helps. The page works without it.
		let request = RuntimeRequest.readSecretKeyHint(
			email: writtenEmail, insecureTransportConfirmed: allowsPlainHttp, serverUrl: serverUrl ?? "")
		if case .succeeded(.secretKeyHintRead(let hint)) = await core.request(request) { keyBegins = hint }
	}

	private func takeSecretKey() {
		secretKey = PrintedKey.secret.grouped(secretKey)
		if secretKey.hasPrefix(PrintedKey.recovery.prefix) { return problem = .signInKeyOther }
		if PrintedKey.secret.missing(in: secretKey) > 0 { return }
		if !PrintedKey.secret.hasOnlyItsSigns(secretKey) { return problem = .keyMistyped }
		steps.append(.password)
	}

	private func signIn() async {
		if masterPassword.isEmpty { return problem = .masterPasswordMissing }
		let request = RuntimeRequest.signIn(
			email: writtenEmail, insecureTransportConfirmed: allowsPlainHttp, masterPassword: masterPassword,
			secretKey: secretKey, serverUrl: serverUrl ?? "")
		masterPassword = ""
		await work {
			switch await core.request(request) {
			case .succeeded(.signedIn(let accountId, _)):
				secretKey = ""
				onSignedIn(accountId)
			case .failed(let error): problem = error.code == .credentialsRejected ? .signInWrong : error.text
			case .succeeded: problem = .mobileErrorUnexpected
			}
		}
	}

	private func work(_ action: () async -> Void) async {
		if isWorking { return }
		(isWorking, problem) = (true, nil)
		await action()
		isWorking = false
	}

	/// What was wrong is no longer said once somebody corrects it.
	private func corrected(_ before: String, _ now: String) { if before != now, !now.isEmpty { problem = nil } }
}
