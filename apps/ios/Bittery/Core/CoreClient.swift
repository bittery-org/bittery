/// The one way to the Runtime. It owns keys, data and policy; the app asks and shows.
protocol CoreClient: Sendable {
	func request(_ request: RuntimeRequest) async -> RuntimeOutcome

	/// Every value is the whole state. `nil` says that nothing of the last one may be shown any more, because
	/// the Account locked. Ends with a `CoreFailure` when there is nothing to observe, such as storage that
	/// cannot be read.
	func observe(_ observation: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error>
}

/// Says only the code. What Core writes beside it is not for a person and not for a log.
struct CoreFailure: Error {
	let code: RuntimeErrorCode
}
