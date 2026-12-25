import Foundation

/// The one way to the Runtime. It owns keys, data and policy; the app asks and shows.
protocol CoreClient: Sendable {
	func request(_ request: RuntimeRequest) async -> RuntimeOutcome

	/// The same with a file that Core reads or fills. Core closes it, however that ends.
	func request(_ request: RuntimeRequest, file: Int32) async -> RuntimeOutcome

	/// Every value is the whole state. `nil` says that nothing of the last one may be shown any more, because
	/// the Account locked. Ends with a `CoreFailure` when there is nothing to observe, such as storage that
	/// cannot be read.
	func observe(_ observation: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error>

	/// The sign of a website or the picture of a Vault. It goes the same way to the Server as everything else.
	func picture(_ url: String) async -> Data?

	/// The app goes to sleep. iOS ends one that sleeps with a lock on a file that others may use.
	func sleep() async

	/// Comes before anything else once somebody is back. Answers whether what is observed still counts: if the
	/// databases were reset meanwhile, everything has to be asked for anew.
	func wake() async -> Bool

	/// Ends all work and lets go of every file. The next question opens it again.
	func shutdown() async
}

extension CoreClient {
	func request(_ request: RuntimeRequest, file: Int32) async -> RuntimeOutcome {
		close(file)
		return .failed(RuntimeError(code: .sourceFailure, message: ""))
	}

	func picture(_ url: String) async -> Data? { nil }
	func sleep() async {}
	func wake() async -> Bool { true }
	func shutdown() async {}
}

/// Says only the code. What Core writes beside it is not for a person and not for a log.
struct CoreFailure: Error {
	let code: RuntimeErrorCode
}
