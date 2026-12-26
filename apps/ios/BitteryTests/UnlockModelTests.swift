import Testing
@testable import Bittery

@MainActor
struct UnlockModelTests {
	private actor RefusingCore: CoreClient {
		let error: RuntimeError
		private(set) var asked = 0

		init(_ error: RuntimeError) { self.error = error }

		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			asked += 1
			return .failed(error)
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	private func attempt(_ model: UnlockModel) async {
		model.masterPassword = "correct horse"
		await model.open()
	}

	@Test func aWrongPasswordIsGoneFromTheFieldAndTheThirdOneGetsMoreHelp() async {
		let model = UnlockModel(core: RefusingCore(RuntimeError(code: .credentialsRejected, message: "")), accountId: "a")
		await attempt(model)
		#expect(model.masterPassword.isEmpty)
		#expect(model.unlock == .refused(.unlockWrong, times: 1))
		await attempt(model)
		await attempt(model)
		#expect(model.unlock == .refused(.unlockWrongAgain, times: 3))
	}

	/// With a new Secret Key the right password never fits again, and trying on does not help.
	@Test func afterTheSessionHasEndedTheFirstWrongPasswordNamesTheWayOut() async {
		for isKnownBefore in [true, false] {
			let model = UnlockModel(core: RefusingCore(RuntimeError(code: .credentialsRejected, message: "")), accountId: "lena")
			model.isSessionOver = isKnownBefore
			await attempt(model)
			model.isSessionOver = true
			#expect(model.unlock == .refused(.unlockWrongEnded, times: 1))
		}
	}

	@Test(.timeLimit(.minutes(1))) func aPauseCountsDownAndNothingIsAskedMeanwhile() async throws {
		let problem = TeamPageProblem(
			code: .rateLimited, fieldErrors: [], message: "", requestId: "", retryAfterSeconds: 1, retryable: true, status: 429)
		let core = RefusingCore(RuntimeError(code: .rateLimited, message: "", teamPageProblem: problem))
		let model = UnlockModel(core: core, accountId: "a")
		let first = Task { await attempt(model) }
		while !model.isPaused, !Task.isCancelled { await Task.yield() }
		await attempt(model)
		#expect(await core.asked == 1)
		await first.value
		#expect(model.unlock == .rested)
	}

	@Test func aFaceOpensAndWhoeverWritesIsNotAskedForIt() async {
		var opened = false
		let model = UnlockModel(core: FakeCore(withBiometrics: ["lena"]), accountId: "lena") { opened = $0 == nil }
		#expect(!model.isWithBiometrics)
		await model.readBiometrics(of: ["lena"])
		#expect(model.isWithBiometrics)
		model.masterPassword = "c"
		#expect(!model.isWithBiometrics)
		model.masterPassword = ""
		await model.openWithBiometrics()
		#expect(opened)
	}

	@Test(arguments: [(BiometricFailure.cancelled, Unlock.asking, true), (.enrollmentChanged, .refused(.unlockBiometricFailed, times: 1), false)])
	func aFaceThatDoesNotFitLeadsToTheMasterPassword(failure: BiometricFailure, shown: Unlock, asksAgain: Bool) async {
		let model = UnlockModel(core: FakeCore(withBiometrics: ["lena"], faceFailure: failure), accountId: "lena")
		await model.readBiometrics(of: ["lena"])
		await model.openWithBiometrics()
		#expect(model.unlock == shown)
		#expect(model.isWithBiometrics == asksAgain)
	}
}
