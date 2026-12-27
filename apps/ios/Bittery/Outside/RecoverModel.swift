import Foundation

/// Somebody who has their kit, but not their master password any more.
struct Forgotten: Equatable {
	/// For Core alone. It may be the whole address.
	let serverUrl: String
	let email: String
	let allowsPlainHttp: Bool
	var sendsMail: Bool? = nil
}

enum RecoverStep: Int, CaseIterable { case email, code, recoveryKey, password, kit }

/// How the last try ended without new credentials that this page could show.
enum NotRecovered {
	case notChanged, unknown

	var title: LocalizedStringResource { self == .unknown ? .recoverUnknownTitle : .recoverNotChangedTitle }
	var text: LocalizedStringResource { self == .unknown ? .recoverUnknownText : .recoverNotChangedText }
}

/// Email, code, Recovery Key, a new password, a new kit. Nothing changes before the new kit is saved, so one of the two
/// sheets always opens the Account. The keys live only here.
@MainActor @Observable
final class RecoverModel {
	private static let shortest = 8
	static let codeLength = 6
	static let checkedLength = 5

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
	/// Nobody reads about a mail before it is certain that this Server sends any.
	private(set) var sendsMail = false
	/// The address of the recovery that Core knows of. Nothing before the first one.
	private var begunFor: String?
	private(set) var ended: NotRecovered?
	/// The new sheet. It does not count yet.
	private(set) var kit: EmergencyKit?
	private(set) var isSaved = false
	/// The end of the new Secret Key, from whoever has looked at the sheet.
	var lastCharacters = "" { didSet { if lastCharacters != oldValue { problem = nil } } }
	private let onDone: (_ accountId: String?) -> Void
	let who: Forgotten
	private let core: any CoreClient

	/// `onDone` comes without an Account if this Device could not open it.
	init(core: any CoreClient, who: Forgotten, onDone: @escaping (_ accountId: String?) -> Void) {
		(self.core, self.who, self.onDone, email) = (core, who, onDone, who.email)
		sendsMail = who.sendsMail ?? false
	}

	var address: String { email.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }

	/// Where a step is among all of them. A Server that sends no mail skips the code.
	func place(of step: RecoverStep) -> (Int, of: Int) {
		let steps = RecoverStep.allCases.filter { sendsMail || $0 != .code }
		return ((steps.firstIndex(of: step) ?? 0) + 1, of: steps.count)
	}

	/// Whoever needs no code should not read about one.
	func open() async {
		// Sign-in already checked the address. Searching again would discard a confirmed replacement key.
		guard who.sendsMail == nil, begunFor == nil else { return }
		let request = RuntimeRequest.findServer(address: who.serverUrl, insecureTransportConfirmed: who.allowsPlainHttp)
		guard case .succeeded(.serverSearched(.found(let sendsMail, _))) = await core.request(request), begunFor == nil else { return }
		self.sendsMail = sendsMail
	}

	func sendCode() async {
		guard isEmail(address) else { return problem = .signInEmailInvalid }
		await work {
			guard let isCodeNeeded = await send() else { return }
			ended = nil
			steps = [isCodeNeeded ? .code : .recoveryKey]
		}
	}

	func sendAgain() async {
		isSentAgain = false
		await work {
			guard let isCodeNeeded = await send() else { return }
			// Otherwise the Server sends no mail any more.
			if isCodeNeeded { isSentAgain = true } else { steps = [.recoveryKey] }
		}
	}

	/// Begins a recovery. Whether the person has to enter a code, or nothing if it went wrong. The Server never says
	/// whether there is an Account for this address.
	private func send() async -> Bool? {
		let request = RuntimeRequest.sendRecoveryCode(email: address, insecureTransportConfirmed: who.allowsPlainHttp, serverUrl: who.serverUrl)
		switch await core.request(request) {
		case .succeeded(.recoveryBegun(let isCodeNeeded)):
			// What somebody wrote belongs to the address. Core has forgotten the keys of the kit in every case.
			if begunFor != address { forget() }
			(begunFor, sendsMail, kit, isSaved) = (address, isCodeNeeded, nil, false)
			return isCodeNeeded
		case .succeeded: break
		case .failed(let error): problem = error.code == .authenticationUnavailable ? .recoverEmailRefused : error.text
		}
		return nil
	}

	func checkCode() async {
		if code.count != Self.codeLength { return }
		let request = RuntimeRequest.verifyRecovery(
			code: code, email: address, insecureTransportConfirmed: who.allowsPlainHttp, serverUrl: who.serverUrl)
		await work {
			switch await core.request(request) {
			case .succeeded(.recoveryCodeChecked(true)): steps.append(.recoveryKey)
			case .succeeded: problem = .recoverCodeWrong
			case .failed(let error): problem = error.text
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

	func takeKey() async {
		recoveryKey = PrintedKey.recovery.grouped(recoveryKey)
		if recoveryKey.hasPrefix(PrintedKey.secret.prefix) { return problem = .recoverKeyOther }
		if PrintedKey.recovery.missing(in: recoveryKey) > 0 { return }
		if !PrintedKey.recovery.hasOnlyItsSigns(recoveryKey) { return problem = .keyMistyped }
		await work {
			switch await core.request(.prepareRecovery(recoveryKey: recoveryKey)) {
			case .succeeded(.recoveryPrepared(let kit)):
				(self.kit, isSaved) = (kit, false)
				steps.append(.password)
			case .succeeded: problem = .recoverKeyRejected
			case .failed(let error): if error.code.isWorthAnotherTry { problem = error.text } else { begin(.notChanged) }
			}
		}
	}

	func takePassword() {
		if password.count < Self.shortest { return problem = .masterPasswordTooShort }
		if password != again { return isNotTheSame = true }
		steps.append(.kit)
	}

	func noteSaved() { isSaved = true }

	/// Whoever has looked at the sheet writes its end. The settings say that from then on.
	func check() async {
		guard lastCharacters.count == Self.checkedLength, kit?.secretKey?.hasSuffix(lastCharacters) == true else { return problem = .kitCheckWrong }
		await recover()
	}

	/// Only now the new password and the new sheet count.
	func recover() async {
		await work {
			switch await core.request(.recoverAccount(newMasterPassword: password)) {
			case .succeeded(.accountRecovered(let accountId)):
				if let accountId, !lastCharacters.isEmpty {
					_ = await core.request(.checkEmergencyKit(accountId: accountId, lastCharacters: lastCharacters))
				}
				forget()
				onDone(accountId)
			case .succeeded: begin(.unknown)
			case .failed(let error):
				if error.code.isWorthAnotherTry { problem = error.code == .rateLimited ? error.text : .recoverPasswordNoConnection }
				else { begin(error.code.mayHaveCounted ? .unknown : .notChanged) }
			}
		}
	}

	/// Core keeps the proof of the address until then.
	func leave() {
		forget()
		Task { [core] in _ = await core.request(.discardAccountSetup) }
	}

	private func begin(_ why: NotRecovered) {
		ended = why
		steps = []
		forget()
	}

	private func forget() { (code, recoveryKey, password, again, lastCharacters, kit) = ("", "", "", "", "", nil) }

	private func work(_ action: () async -> Void) async {
		if isWorking { return }
		(isWorking, problem) = (true, nil)
		await action()
		isWorking = false
	}
}
