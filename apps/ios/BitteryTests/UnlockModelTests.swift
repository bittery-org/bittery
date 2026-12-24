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

	@Test func aPauseCountsDownAndNothingIsAskedMeanwhile() async throws {
		let problem = TeamPageProblem(
			code: .rateLimited, fieldErrors: [], message: "", requestId: "", retryAfterSeconds: 1, retryable: true, status: 429)
		let core = RefusingCore(RuntimeError(code: .rateLimited, message: "", teamPageProblem: problem))
		let model = UnlockModel(core: core, accountId: "a")
		let first = Task { await attempt(model) }
		while !model.isPaused { await Task.yield() }
		await attempt(model)
		#expect(await core.asked == 1)
		await first.value
		#expect(model.unlock == .rested)
	}
}
