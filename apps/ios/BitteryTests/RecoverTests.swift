import Foundation
import Testing
@testable import Bittery

@MainActor
struct RecoverTests {
	/// Answers as the test wants, and keeps what was asked.
	private actor RecoverCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private let recovered: RuntimeOutcome

		init(_ recovered: RuntimeOutcome = .succeeded(.accountRecovered(accountId: "lena", secretKey: "A3-NEW"))) { self.recovered = recovered }

		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			requests.append(request)
			return switch request {
			case .sendRecoveryCode: .succeeded(.recoveryCodeSent)
			case .verifyRecovery(let code, _, _, _): .succeeded(.recoveryCodeChecked(accepted: code == "123456"))
			case .recoverAccount: recovered
			case .findServer: .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: "https://closed.example")))
			case .readEmergencyKit(let text):
				.succeeded(.emergencyKitRead(kit: EmergencyKit(email: "lena@brandt.example", recoveryKey: text == "both" ? RecoverTests.key : nil, secretKey: "A3-OLD", serverUrl: "https://closed.example")))
			default: .succeeded(.accountSetupDiscarded)
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	private nonisolated static let key = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-34567-ABCDE"
	private let who = Forgotten(serverUrl: "https://closed.example/open#secret", email: "Lena@Brandt.example ", allowsPlainHttp: false)

	/// Up to the page for the new password.
	private func proved(_ core: RecoverCore) async -> RecoverModel {
		let model = RecoverModel(core: core, who: who)
		await model.sendCode()
		model.code = "123456"
		await model.checkCode()
		model.recoveryKey = Self.key
		model.takeKey()
		(model.password, model.again) = ("correct horse", "correct horse")
		return model
	}

	@Test func fourAnswersOpenTheAccountAndNothingThatWasTypedStays() async {
		let core = RecoverCore()
		let model = await proved(core)
		#expect(model.steps == [.code, .recoveryKey, .password])
		await model.recover()
		#expect(model.steps == [.kit])
		#expect(model.recovered?.accountId == "lena" && model.recovered?.secretKey == "A3-NEW")
		#expect(model.code.isEmpty && model.recoveryKey.isEmpty && model.password.isEmpty && model.again.isEmpty)
		// The whole address goes to Core, or a closed Server would not answer.
		#expect(
			await core.requests.first
				== .sendRecoveryCode(email: "lena@brandt.example", insecureTransportConfirmed: false, serverUrl: "https://closed.example/open#secret"))
		#expect(await core.requests.last == .recoverAccount(newMasterPassword: "correct horse", recoveryKey: Self.key))
	}

	@Test func aWrongCodeAndAKeyThatOpensNothingLeadNowhere() async {
		let model = await proved(RecoverCore(.succeeded(.recoveryKeyRejected)))
		await model.recover()
		#expect(model.steps == [.code, .recoveryKey])
		#expect(model.problem?.key == LocalizedStringResource.recoverKeyRejected.key)

		let other = RecoverModel(core: RecoverCore(), who: who)
		await other.sendCode()
		other.code = "000000"
		await other.checkCode()
		#expect(other.steps == [.code])
		#expect(other.problem?.key == LocalizedStringResource.recoverCodeWrong.key)
	}

	@Test func twoDifferentPasswordsOrAShortOneAreNeverSent() async {
		let core = RecoverCore()
		let model = await proved(core)
		model.again = "correct house"
		await model.recover()
		#expect(model.isNotTheSame)
		(model.password, model.again) = ("short", "short")
		await model.recover()
		#expect(model.problem?.key == LocalizedStringResource.masterPasswordTooShort.key)
		#expect(await !core.requests.contains { if case .recoverAccount = $0 { true } else { false } })
	}

	/// Whether the new password counts decides whether somebody can sign in, so the page may not guess.
	@Test(arguments: [
		(RuntimeErrorCode.outcomeUnknown, NotRecovered?.some(.unknown), [RecoverStep]()), (.accessDenied, .notChanged, []),
		(.connectionRequired, nil, [.code, .recoveryKey, .password]), (.rateLimited, nil, [.code, .recoveryKey, .password]),
	])
	func aFailureSaysWhatBecameOfThePassword(code: RuntimeErrorCode, ended: NotRecovered?, steps: [RecoverStep]) async {
		let model = await proved(RecoverCore(.failed(RuntimeError(code: code, message: ""))))
		await model.recover()
		#expect(model.ended == ended && model.steps == steps)
		#expect((model.problem == nil) == (ended != nil))
		#expect(model.password.isEmpty == (ended != nil))
	}

	@Test func aKitGivesItsRecoveryKeyAndNothingElse() async {
		let model = RecoverModel(core: RecoverCore(), who: who)
		#expect(await model.readCode("both"))
		#expect(model.recoveryKey == Self.key)
		model.recoveryKey = ""
		#expect(await model.readCode("only the other"))
		#expect(model.recoveryKey.isEmpty)
		#expect(model.problem?.key == LocalizedStringResource.kitReadNoRecovery.key)
		// Somebody typed the other key of the sheet.
		model.recoveryKey = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"
		model.takeKey()
		#expect(model.problem?.key == LocalizedStringResource.recoverKeyOther.key)
	}

	@Test func aServerWithoutMailSaysSoAtTheBeginning() async {
		let model = RecoverModel(core: RecoverCore(), who: who)
		await model.open()
		#expect(!model.sendsMail)
	}
}
