import Foundation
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
			case .findServer("bittery.test", _): .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: SignInModelTests.address)))
			case .findServer(SignInModelTests.address, _): .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: SignInModelTests.address)))
			case .findServer(SignInModelTests.pairingLink, _): .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: SignInModelTests.pairingLink)))
			case .findServer("closed.test", _): .succeeded(.serverSearched(answer: .closed(hasSecret: false)))
			case .findServer("closed.test/open#k7qm", _): .succeeded(.serverSearched(answer: .closed(hasSecret: false)))
			case .findServer("closed.test/open#aaaa-bbbb-cccc-dddd-eeee", _): .succeeded(.serverSearched(answer: .closed(hasSecret: true)))
			case .findServer("http://home", false): .succeeded(.serverSearched(answer: .notEncrypted))
			case .findServer("http://home", true): .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: "http://home")))
			case .findServer(let link, _) where link.contains("changed.example"): .succeeded(.serverSearched(answer: .keyChanged))
			case .confirmServerKey(let link): .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: link)))
			case .findServer: .succeeded(.serverSearched(answer: .silent))
			case .readSecretKeyHint: .succeeded(.secretKeyHintRead(hint: "A3-ABCDEF"))
			case .readServerCode("kit"): .succeeded(.serverCodeRead(address: SignInModelTests.address))
			case .readServerCode(let text): .succeeded(.serverCodeRead(address: text.hasPrefix("https://") ? text : nil))
			case .readEmergencyKit("kit"):
				.succeeded(.emergencyKitRead(kit: EmergencyKit(email: "lena@brandt.example", secretKey: SignInModelTests.key, serverUrl: SignInModelTests.address)))
			case .readEmergencyKit("older kit"):
				.succeeded(.emergencyKitRead(kit: EmergencyKit(email: "lena@brandt.example", secretKey: SignInModelTests.key, serverUrl: "https://bittery.test/open#aaaa-bbbb-cccc-dddd-eeee")))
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
	/// What stands behind the # opens the Server.
	private nonisolated static let address = "https://bittery.test/open#k7qm-x2pd-9rtw-h4vz-c3nb"
	private nonisolated static let pairingLink = address + "?pin=" + String(repeating: "ab", count: 32)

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
			secretKey: Self.key, serverUrl: Self.address))
	}

	@Test(arguments: [
		("closed.test", LocalizedStringResource.closedPartMissing), ("closed.test/open#k7qm", .closedCutOff),
		("closed.test/open#aaaa-bbbb-cccc-dddd-eeee", .closedRefused),
	])
	func aClosedServerSaysWhatIsWrongWithTheAddress(address: String, problem: LocalizedStringResource) async {
		let model = SignInModel(core: OneServer(), known: nil) { _ in }
		model.address = address
		await model.next()
		#expect(model.problem?.key == problem.key)
		#expect(model.steps.isEmpty)
	}

	@Test func aDifferentKeyNeedsConfirmationEvenWhenTheNameIsTheSame() async {
		let core = OneServer()
		let model = SignInModel(core: core, known: nil) { _ in }
		let link = "https://changed.example/open#k7qm-x2pd-9rtw-h4vz-c3nb?pin=" + String(repeating: "cd", count: 32)
		#expect(await model.readAddress(ofCode: link))
		#expect(model.steps.isEmpty && model.needsKeyConfirmation)
		model.confirmsKey = true
		#expect(await model.readAddress(ofCode: link))
		#expect(!model.confirmsKey && model.steps.isEmpty)
		model.confirmsKey = true
		await model.next()
		#expect(await core.requests.last == .confirmServerKey(address: link))
		#expect(model.steps == [.email])

		let recovery = RecoverModel(core: core, who: model.forgotten) { _ in }
		await recovery.open()
		#expect(await core.requests.last == .confirmServerKey(address: link))
		#expect(recovery.who.serverUrl == link)
	}

	@Test func aServerCodeKeepsThePinAndStillAsksForBothSecrets() async {
		let core = OneServer()
		let model = SignInModel(core: core, known: nil) { _ in Issue.record("Signed in without a password") }
		#expect(await model.readAddress(ofCode: Self.pairingLink))
		#expect(model.address == "bittery.test")
		#expect(await core.requests.last == .findServer(address: Self.pairingLink, insecureTransportConfirmed: false))
		#expect(model.steps == [.email])
		model.email = "lena@brandt.example"
		await model.next()
		#expect(model.steps.last == .secretKey && model.secretKey.isEmpty)
		#expect(await model.readCode("kit"))
		await model.next()
		#expect(model.steps.last == .password)
	}

	@Test func aKitBringsTheWholeAddressAndThePageShowsOnlyItsHost() async {
		let core = OneServer()
		let model = SignInModel(core: core, known: nil) { _ in }
		#expect(await model.readAddress(ofCode: "something else") == false)
		#expect(await model.readAddress(ofCode: "kit"))
		#expect(model.steps == [.email])
		#expect(model.address == "bittery.test")
		#expect(model.serverHost == "bittery.test")
		#expect(model.secretKey.isEmpty)
		#expect(await core.requests.last == .findServer(address: Self.address, insecureTransportConfirmed: false))
	}

	@Test func aKitFromBeforeTheNewAddressIsForTheSameServer() async {
		let model = await model()
		#expect(await model.readCode("older kit"))
		#expect(model.otherKit == nil)
		#expect(model.secretKey == Self.key)
	}

	@Test(arguments: [("https://a.example/open#k7qm-x2pd", "a.example"), ("http://localhost:3710", "localhost:3710"), ("", ""), ("shop.example/login", "shop.example"), ("nas.home:5000", "nas.home:5000"),
		("https://аррӏе.example", "xn--80ak6aa92e.example"), ("https://shop.example:443", "shop.example")])
	func onlyTheHostIsShown(address: String, host: String) {
		#expect(hostOf(address) == host)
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
