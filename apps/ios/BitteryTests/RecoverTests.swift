import Foundation
import Testing
@testable import Bittery

@MainActor
struct RecoverTests {
	/// Answers as the test wants, and keeps what was asked.
	private actor RecoverCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private let (prepared, recovered): (RuntimeOutcome, RuntimeOutcome)
		private let (sendsMail, seemsToSendMail): (Bool, Bool)
		private var isReachable = true

		init(
			prepared: RuntimeOutcome = .succeeded(.recoveryPrepared(kit: RecoverTests.newKit)),
			recovered: RuntimeOutcome = .succeeded(.accountRecovered(accountId: "lena")),
			sendsMail: Bool = true, seemsToSendMail: Bool? = nil
		) {
			(self.prepared, self.recovered) = (prepared, recovered)
			(self.sendsMail, self.seemsToSendMail) = (sendsMail, seemsToSendMail ?? sendsMail)
		}

		func reach(_ isReachable: Bool) { self.isReachable = isReachable }

		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			requests.append(request)
			return switch request {
			case .findServer where !isReachable, .prepareRecovery where !isReachable: .failed(RuntimeError(code: .connectionRequired, message: ""))
			case .sendRecoveryCode: .succeeded(.recoveryBegun(codeRequired: sendsMail))
			case .verifyRecovery(let code, _, _, _): .succeeded(.recoveryCodeChecked(accepted: code == "123456"))
			case .prepareRecovery: prepared
			case .recoverAccount: recovered
			case .findServer: .succeeded(.serverSearched(answer: .found(sendsMail: seemsToSendMail, serverUrl: "https://closed.example/open#secret")))
			case .readEmergencyKit(let text):
				.succeeded(.emergencyKitRead(kit: EmergencyKit(email: "lena@brandt.example", recoveryKey: text == "both" ? RecoverTests.key : nil, secretKey: "A3-OLD", serverUrl: "https://closed.example")))
			case .discardAccountSetup: .succeeded(.accountSetupDiscarded)
			case .checkEmergencyKit(_, let last): .succeeded(.emergencyKitChecked(isRight: last == "QPZ2L"))
			default: .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}

		var hasChanged: Bool { requests.contains { if case .recoverAccount = $0 { true } else { false } } }
	}

	@MainActor private final class End { var accountId: String?? }

	private nonisolated static let key = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-34567-ABCDE"
	private nonisolated static let newKit = EmergencyKit(
		email: "lena@brandt.example", recoveryKey: "R1-NEW", secretKey: "A3-NEW-QPZ2L", serverUrl: "https://closed.example/open#secret")
	/// As the page before the app knows it. What opens the Server comes from Core.
	private let who = Forgotten(serverUrl: "https://closed.example", email: "Lena@Brandt.example ", allowsPlainHttp: false)

	/// With the old key in its field.
	private func atTheKey(_ core: RecoverCore, _ end: End = End()) async -> RecoverModel {
		let model = RecoverModel(core: core, who: who) { end.accountId = $0 }
		await model.open()
		await model.sendCode()
		model.code = "123456"
		await model.checkCode()
		model.recoveryKey = Self.key
		return model
	}

	/// Up to the new sheet.
	private func prepared(_ core: RecoverCore, _ end: End = End()) async -> RecoverModel {
		let model = await atTheKey(core, end)
		await model.takeKey()
		(model.password, model.again) = ("correct horse", "correct horse")
		model.takePassword()
		return model
	}

	@Test func nothingChangesBeforeSomebodyHasTheNewSheet() async {
		let (core, end) = (RecoverCore(), End())
		let model = await prepared(core, end)
		#expect(model.steps == [.code, .recoveryKey, .password, .kit])
		// With the whole address, or the sheet opens no closed Server.
		#expect(model.kit == Self.newKit)
		model.noteSaved()
		model.lastCharacters = "AAAAA"
		await model.check()
		#expect(model.problem?.key == LocalizedStringResource.kitCheckWrong.key)
		#expect(await !core.hasChanged)

		model.lastCharacters = "QPZ2L"
		await model.check()
		#expect(end.accountId == .some("lena"))
		#expect(await core.requests.contains(.recoverAccount(newMasterPassword: "correct horse")))
		#expect(await core.requests.contains(.checkEmergencyKit(accountId: "lena", lastCharacters: "QPZ2L")))
		#expect(model.kit == nil && model.code.isEmpty && model.recoveryKey.isEmpty && model.password.isEmpty && model.again.isEmpty)
	}

	/// Core asks the Server for its whole address. Without it there is no sheet.
	@Test func theNewSheetNamesTheWholeAddressOrThereIsNone() async {
		let core = RecoverCore()
		await core.reach(false)
		let model = await atTheKey(core)
		await model.takeKey()
		#expect(model.kit == nil && !model.steps.contains(.password))
		#expect(model.problem?.key == RuntimeErrorCode.connectionRequired.text.key)
		await core.reach(true)
		await model.takeKey()
		#expect(model.kit?.serverUrl == "https://closed.example/open#secret" && model.steps.last == .password)
	}

	@Test func aWrongCodeAndAKeyThatOpensNothingLeadNowhere() async {
		let model = await prepared(RecoverCore(prepared: .succeeded(.recoveryKeyRejected)))
		#expect(!model.steps.contains(.password))
		#expect(model.kit == nil)

		let other = RecoverModel(core: RecoverCore(), who: who) { _ in }
		await other.sendCode()
		other.code = "000000"
		await other.checkCode()
		#expect(other.steps == [.code])
		#expect(other.problem?.key == LocalizedStringResource.recoverCodeWrong.key)
	}

	@Test func twoDifferentPasswordsOrAShortOneLeadToNoSheet() async {
		let model = await prepared(RecoverCore())
		model.steps.removeLast()
		model.again = "correct house"
		model.takePassword()
		#expect(model.isNotTheSame)
		(model.password, model.again) = ("short", "short")
		model.takePassword()
		#expect(model.problem?.key == LocalizedStringResource.masterPasswordTooShort.key)
		#expect(model.steps.last == .password)
	}

	/// Which of the two sheets opens the Account depends on it, so the page may not guess.
	@Test(arguments: [
		(RuntimeErrorCode.outcomeUnknown, NotRecovered?.some(.unknown)), (.cancelled, .unknown), (.accessDenied, .notChanged),
		(.connectionRequired, nil), (.retryableTransport, nil), (.rateLimited, nil),
	])
	func aFailureSaysWhichSheetCounts(code: RuntimeErrorCode, ended: NotRecovered?) async {
		let model = await prepared(RecoverCore(recovered: .failed(RuntimeError(code: code, message: ""))))
		await model.recover()
		#expect(model.ended == ended)
		// The same keys go once more, or somebody begins at the beginning.
		#expect((model.kit != nil) == (ended == nil))
		#expect(model.steps.last == (ended == nil ? .kit : nil))
		#expect((model.problem != nil) == (ended == nil))
	}

	@Test func aKitGivesItsRecoveryKeyAndNothingElse() async {
		let model = RecoverModel(core: RecoverCore(), who: who) { _ in }
		#expect(await model.readCode("both"))
		#expect(model.recoveryKey == Self.key)
		model.recoveryKey = ""
		#expect(await model.readCode("only the other"))
		#expect(model.recoveryKey.isEmpty)
		#expect(model.problem?.key == LocalizedStringResource.kitReadNoRecovery.key)
		// Somebody typed the other key of the sheet.
		model.recoveryKey = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"
		await model.takeKey()
		#expect(model.problem?.key == LocalizedStringResource.recoverKeyOther.key)
	}

	@Test func aKeyAndAPasswordBelongToTheAddressThatTheyWereWrittenFor() async {
		let model = await prepared(RecoverCore())
		model.noteSaved()
		model.steps = []
		// Whoever only looks at the address again keeps them. The kit is gone, because Core has forgotten its keys.
		await model.sendCode()
		#expect(model.recoveryKey == Self.key && model.password == "correct horse" && model.kit == nil && !model.isSaved)
		model.steps = []
		model.email = "ben@brandt.example"
		await model.sendCode()
		#expect(model.recoveryKey.isEmpty && model.password.isEmpty && model.again.isEmpty)
	}

	@Test func aServerWithoutMailAsksForTheRecoveryKeyAndForNoCode() async {
		let core = RecoverCore(sendsMail: false)
		let model = RecoverModel(core: core, who: who) { _ in }
		await model.open()
		#expect(model.place(of: .email) == (1, of: 4) && model.place(of: .recoveryKey) == (2, of: 4) && model.place(of: .kit) == (4, of: 4))
		await model.sendCode()
		#expect(model.steps == [.recoveryKey])
		// Also if nobody could say before how the Server is set up.
		let unknown = RecoverModel(core: core, who: who) { _ in }
		await unknown.sendCode()
		#expect(unknown.place(of: .recoveryKey) == (2, of: 4))
		// What comes later about the Server does not count any more.
		let late = RecoverModel(core: RecoverCore(sendsMail: false, seemsToSendMail: true), who: who) { _ in }
		await late.sendCode()
		await late.open()
		#expect(late.place(of: .recoveryKey) == (2, of: 4))
		model.recoveryKey = Self.key
		await model.takeKey()
		#expect(model.kit == Self.newKit && model.steps == [.recoveryKey, .password])
		#expect(await !core.requests.contains { if case .verifyRecovery = $0 { true } else { false } })
	}
}
