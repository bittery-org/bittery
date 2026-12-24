extension CoreClient {
	/// Hands over every state until the task ends. `nil` says that nothing may be shown any more.
	func watch(_ observation: ObservationRequest, _ show: @MainActor (RuntimeProjection?) -> Void) async {
		do {
			for try await projection in observe(observation) { await show(projection) }
		} catch {
			await show(nil)
		}
	}
}
