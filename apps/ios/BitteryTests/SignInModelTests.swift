import Testing
@testable import Bittery

@MainActor
struct SignInModelTests {
	/// A Server at one address, and one kit.
	private actor OneServer: CoreClient {
		private(set) var requests: [RuntimeRequest] = []

		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			requests.append(request)
			return switch request {
			case .findServer("bittery.test", _): .succeeded(.serverSearched(answer: .found(serverUrl: "https://bittery.test", sendsMail: false)))
			case .findServer("http://home", false): .succeeded(.serverSearched(answer: .notEncrypted))
			case .findServer("http://home", true): .succeeded(.serverSearched(answer: .found(serverUrl: "http://home", sendsMail: false)))
			case .findServer: .succeeded(.serverSearched(answer: .silent))
			case .readSecretKeyHint: .succeeded(.secretKeyHintRead(hint: "A3-ABCDEF"))
			case .readEmergencyKit("kit"):
				.succeeded(.emergencyKitRead(kit: EmergencyKit(email: "lena@brandt.example", secretKey: SignInModelTests.key, serverUrl: "https://bittery.test")))
			case .readEmergencyKit: .succeeded(.emergencyKitRead(kit: nil))
			case .signIn: .succeeded(.signedIn(accountId: "lena", userId: "user"))
			default: .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	private nonisolated static let key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"

	private func model(_ core: OneServer = OneServer(), email: String = "Lena@Brandt.example ", onSignedIn: @escaping (String) -> Void = { _ in }) async -> SignInModel {
		let model = SignInModel(core: core, known: nil, onSignedIn: onSignedIn)
		model.address = "bittery.test"
		await model.next()
		model.email = email
		await model.next()
		return model
	}

	@Test func aNewIPhoneSignsInWithTheKitAndForgetsBothSecrets() async {
		var signedIn: String?
		let core = OneServer()
		let model = await model(core) { signedIn = $0 }
		#expect(model.keyBegins == "A3-ABCDEF")
		#expect(await model.readCode("kit"))
		#expect(model.secretKey == Self.key)
		await model.next()
		model.masterPassword = "correct horse"
		await model.next()
		#expect(signedIn == "lena")
		#expect(model.secretKey.isEmpty && model.masterPassword.isEmpty)
		#expect(await core.requests.last == .signIn(
			email: "Lena@Brandt.example", insecureTransportConfirmed: false, masterPassword: "correct horse",
			secretKey: Self.key, serverUrl: "https://bittery.test"))
	}

	@Test func aWayWithoutEncryptionNeedsAYesForThisAddress() async {
		let model = SignInModel(core: OneServer(), known: nil) { _ in }
		model.address = "http://home"
		await model.next()
		#expect(model.needsConsent && model.steps.isEmpty)
		model.allowsPlainHttp = true
		await model.next()
		#expect(model.steps == [.email])
		model.address = "http://elsewhere"
		#expect(!model.allowsPlainHttp)
	}

	@Test func aKitForSomebodyElseIsOnlyUsedAfterAQuestion() async {
		let model = await model(email: "jonas@brandt.example")
		#expect(await model.readCode("kit"))
		#expect(model.secretKey.isEmpty)
		#expect(model.otherKit?.email == "lena@brandt.example" && model.otherKit?.server == nil)
		model.useOtherKit()
		#expect(model.secretKey == Self.key && model.otherKit == nil)
		#expect(await !model.readCode("a menu"))
	}

	@Test func aRecoveryKeyAndASlipAreToldBeforeAnythingIsSent() async {
		let model = await model()
		model.secretKey = "R1-ABCDEF"
		await model.next()
		#expect(model.problem == .signInKeyOther)
		model.secretKey = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ8"
		#expect(model.problem == nil)
		await model.next()
		#expect(model.problem == .keyMistyped && model.steps.last == .secretKey)
	}
}
