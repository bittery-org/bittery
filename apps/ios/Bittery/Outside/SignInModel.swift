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
	var address: String { didSet { if address != oldValue { (problem, needsConsent, allowsPlainHttp, addressOfKit) = (nil, false, false, nil) } } }
	/// The whole address, as a kit says it. The page shows only its host.
	private var addressOfKit: String?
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
	/// What a page may show of it.
	var serverHost: String { hostOf(serverUrl ?? "") }
	/// How the Secret Key begins. Whoever has two kits sees which one is meant.
	private(set) var keyBegins: String?
	/// A kit that names another Server or address than the person did. It waits for an answer.
	var otherKit: OtherKit?

	private let core: any CoreClient
	private let onSignedIn: (String) -> Void

	/// Why nothing of the Account is here any more, if somebody ended it from elsewhere.
	let ended: AccountWaitingReason?

	/// `known` is an Account that is here and only needs its Secret Key again.
	init(
		core: any CoreClient, known: AccountDisplayIdentity?, ended: AccountWaitingReason? = nil, onSignedIn: @escaping (String) -> Void
	) {
		(self.core, self.ended, self.onSignedIn) = (core, ended, onSignedIn)
		address = known.map { hostOf($0.serverUrl) } ?? ""
		if ended == .serverClosed { problem = .closedRefused }
		email = known?.email ?? ""
	}

	var writtenEmail: String { email.trimmingCharacters(in: .whitespacesAndNewlines) }

	var forgotten: Forgotten { Forgotten(serverUrl: serverUrl ?? "", email: writtenEmail, allowsPlainHttp: allowsPlainHttp) }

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
			guard let text = await KitFile.text(in: file), await findServer(onKit: text) else { return problem = .kitReadNoKit }
		}
	}

	/// From the camera. Answers whether the text is a kit.
	func readAddress(ofCode text: String) async -> Bool {
		var isKit = false
		await work { isKit = await findServer(onKit: text) }
		return isKit
	}

	private func findServer(onKit text: String) async -> Bool {
		guard case .succeeded(.emergencyKitRead(let kit?)) = await core.request(.readEmergencyKit(text: text)) else { return false }
		address = hostOf(kit.serverUrl)
		addressOfKit = kit.serverUrl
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
		let answer = await core.request(.findServer(address: addressOfKit ?? address, insecureTransportConfirmed: allowsPlainHttp))
		switch answer {
		case .failed(let error): problem = error.code.text
		case .succeeded(.serverSearched(.found(_, let url))):
			serverUrl = url
			steps.append(.email)
		case .succeeded(.serverSearched(.notEncrypted)): needsConsent = true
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
			case .failed(let error): problem = error.code == .credentialsRejected ? .signInWrong : error.code.text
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

/// The Server as people read it. What stands behind the address opens it, so no page shows that.
func hostOf(_ serverUrl: String) -> String {
	guard let url = URLComponents(string: serverUrl), let host = url.host else { return "" }
	return url.port.map { "\(host):\($0)" } ?? host
}
