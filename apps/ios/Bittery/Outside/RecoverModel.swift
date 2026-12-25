import Foundation

/// Somebody who has their kit, but not their master password any more.
struct Forgotten: Equatable {
	/// For Core alone. It may be the whole address.
	let serverUrl: String
	let email: String
	let allowsPlainHttp: Bool
}

enum RecoverStep: Int, CaseIterable { case email, code, recoveryKey, password, kit }

/// How the last try ended without new credentials that this page could show.
enum NotRecovered {
	case notChanged, unknown

	var title: LocalizedStringResource { self == .unknown ? .recoverUnknownTitle : .recoverNotChangedTitle }
	var text: LocalizedStringResource { self == .unknown ? .recoverUnknownText : .recoverNotChangedText }
}

/// Email, code, Recovery Key, a new password. The keys live only here.
@MainActor @Observable
final class RecoverModel {
	private static let shortest = 8
	static let codeLength = 6

	/// The steps after the first one.
	var steps: [RecoverStep] = [] { didSet { if steps != oldValue { (problem, isSentAgain) = (nil, false) } } }
	var email: String { didSet { if email != oldValue { problem = nil } } }
	var code = "" { didSet { if code != oldValue { problem = nil } } }
	var recoveryKey = "" { didSet { if recoveryKey != oldValue { problem = nil } } }
	var password = "" { didSet { if password != oldValue { (problem, isNotTheSame) = (nil, false) } } }
	var again = "" { didSet { if again != oldValue { isNotTheSame = false } } }
	private(set) var problem: LocalizedStringResource?
	private(set) var isNotTheSame = false
	private(set) var isSentAgain = false
	private(set) var isWorking = false
	private(set) var sendsMail = true
	private(set) var ended: NotRecovered?
	private(set) var recovered: Recovered?
	let who: Forgotten
	private let core: any CoreClient

	init(core: any CoreClient, who: Forgotten) {
		(self.core, self.who, email) = (core, who, who.email)
	}

	var address: String { email.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }

	/// Without mail there is no code, and nobody should learn that at the end.
	func open() async {
		let request = RuntimeRequest.findServer(address: who.serverUrl, insecureTransportConfirmed: who.allowsPlainHttp)
		if case .succeeded(.serverSearched(.found(let sendsMail, _))) = await core.request(request) { self.sendsMail = sendsMail }
	}

	func sendCode() async {
		guard isEmail(address) else { return problem = .signInEmailInvalid }
		await work {
			guard await send() else { return }
			ended = nil
			steps = [.code]
		}
	}

	func sendAgain() async {
		isSentAgain = false
		await work { isSentAgain = await send() }
	}

	/// The Server never says whether there is an Account for this address.
	private func send() async -> Bool {
		let request = RuntimeRequest.sendRecoveryCode(email: address, insecureTransportConfirmed: who.allowsPlainHttp, serverUrl: who.serverUrl)
		guard case .failed(let error) = await core.request(request) else { return true }
		problem = error.code == .authenticationUnavailable ? .recoverEmailRefused : error.code.text
		return false
	}

	func checkCode() async {
		if code.count != Self.codeLength { return }
		let request = RuntimeRequest.verifyRecovery(
			code: code, email: address, insecureTransportConfirmed: who.allowsPlainHttp, serverUrl: who.serverUrl)
		await work {
			switch await core.request(request) {
			case .succeeded(.recoveryCodeChecked(true)): steps.append(.recoveryKey)
			case .succeeded: problem = .recoverCodeWrong
			case .failed(let error): problem = error.code.text
			}
		}
	}

	/// From the camera. Answers whether the text is a kit. Its other key is not kept.
	func readCode(_ text: String) async -> Bool {
		guard case .succeeded(.emergencyKitRead(let kit?)) = await core.request(.readEmergencyKit(text: text)) else { return false }
		if let key = kit.recoveryKey { recoveryKey = key } else { problem = .kitReadNoRecovery }
		return true
	}

	func readFile(_ file: URL) async {
		await work {
			guard let text = await KitFile.text(in: file), await readCode(text) else { return problem = .kitReadNoKit }
		}
	}

	func takeKey() {
		recoveryKey = PrintedKey.recovery.grouped(recoveryKey)
		if recoveryKey.hasPrefix(PrintedKey.secret.prefix) { return problem = .recoverKeyOther }
		if PrintedKey.recovery.missing(in: recoveryKey) > 0 { return }
		if !PrintedKey.recovery.hasOnlyItsSigns(recoveryKey) { return problem = .keyMistyped }
		steps.append(.password)
	}

	func recover() async {
		if password.count < Self.shortest { return problem = .masterPasswordTooShort }
		if password != again { return isNotTheSame = true }
		await work {
			switch await core.request(.recoverAccount(newMasterPassword: password, recoveryKey: recoveryKey)) {
			case .succeeded(.accountRecovered(let accountId, let secretKey)):
				recovered = Recovered(accountId: accountId, secretKey: secretKey, masterPassword: password)
				forget()
				steps = [.kit]
			case .succeeded:
				steps.removeLast()
				problem = .recoverKeyRejected
			case .failed(let error):
				switch error.code {
				// The code still counts, so the person stays here and tries again later.
				case .rateLimited: problem = error.code.text
				case .connectionRequired, .retryableTransport: problem = .recoverPasswordNoConnection
				default: begin(error.code.mayHaveCounted ? .unknown : .notChanged)
				}
			}
		}
	}

	/// Core keeps the proof of the address until then.
	func leave() {
		forget()
		recovered = nil
		Task { [core] in _ = await core.request(.discardAccountSetup) }
	}

	private func begin(_ why: NotRecovered) {
		ended = why
		steps = []
		forget()
	}

	private func forget() { (code, recoveryKey, password, again) = ("", "", "", "") }

	private func work(_ action: () async -> Void) async {
		if isWorking { return }
		(isWorking, problem) = (true, nil)
		await action()
		isWorking = false
	}
}

/// The new credentials count. The kit comes next, for whoever has the Account open here.
struct Recovered {
	let accountId: String?
	let secretKey: String
	let masterPassword: String
}
