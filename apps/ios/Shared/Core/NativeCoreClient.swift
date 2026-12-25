import Foundation

/// The Runtime in Rust. It opens with the first question, and again after its databases could not be read.
actor NativeCoreClient: CoreClient {
	private let open: @Sendable () async throws -> BitteryCore
	private var opening: Task<BitteryCore, any Error>?
	private var closing: Task<Void, Never>?

	init(open: @escaping @Sendable () async throws -> BitteryCore) {
		self.open = open
	}

	func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
		await answer(request) { core, question in try await core.request(requestJson: question) }
	}

	func request(_ request: RuntimeRequest, file: Int32) async -> RuntimeOutcome {
		// Until Rust has it, nobody else closes it.
		var isOurs = true
		defer { if isOurs { close(file) } }
		return await answer(request) { core, question in
			isOurs = false
			return try await core.requestWithFile(requestJson: question, file: file)
		}
	}

	private func answer(_ request: RuntimeRequest, _ ask: (BitteryCore, String) async throws -> String) async -> RuntimeOutcome {
		do {
			let core = try await core()
			let question = try spelled(request)
			// It throws if Rust stops in the middle of it. What it says about that is not for a person.
			let answer = try await ask(core, question)
			let outcome = try JSONDecoder().decode(RuntimeOutcome.self, from: Data(answer.utf8))
			if case .succeeded(.localDataReset) = outcome { leave(core) }
			return outcome
		} catch {
			// `iosSurface` names what the app asks and what it understands, and nothing else notices a missing answer.
			if error is DecodingError { assertionFailure("Core has answered something that this app does not know") }
			return .failed(RuntimeError(code: code(of: error), message: ""))
		}
	}

	nonisolated func observe(_ observation: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
		// Every frame that the app asks for is complete, so only the newest one matters.
		AsyncThrowingStream(bufferingPolicy: .bufferingNewest(1)) { shown in
			let watching = Task {
				do {
					let core = try await self.core()
					let (frames, sent) = AsyncStream.makeStream(of: String?.self, bufferingPolicy: .bufferingNewest(1))
					let handle = try await self.handle(on: core, for: observation, sink: Sink(sent))
					for await frame in frames {
						shown.yield(try frame.map { try JSONDecoder().decode(RuntimeProjection.self, from: Data($0.utf8)) })
					}
					// Freeing it ends the observation.
					withExtendedLifetime(handle) {}
					shown.finish()
				} catch {
					shown.finish(throwing: CoreFailure(code: code(of: error)))
				}
			}
			shown.onTermination = { _ in watching.cancel() }
		}
	}

	func picture(_ url: String) async -> Data? {
		guard let core = try? await core() else { return nil }
		return await core.picture(url: url)
	}

	func sleep() async {
		// Nothing to let go of if it never opened.
		guard let core = try? await opening?.value else { return }
		try? await core.sleep()
	}

	func wake() async -> Bool {
		guard let core = try? await opening?.value else { return true }
		do {
			try await core.wake()
			return true
		} catch {
			leave(core)
			return false
		}
	}

	func shutdown() async {
		if let core = try? await opening?.value { leave(core) }
		await closing?.value
	}

	private func core() async throws -> BitteryCore {
		await closing?.value
		if opening == nil { opening = Task { [open] in try await Self.speaking(open()) } }
		let own = opening
		do {
			return try await own!.value
		} catch {
			if opening == own { opening = nil }
			throw error
		}
	}

	/// The Server writes its mails in the language of the app. iOS starts the app anew when somebody changes that.
	private static func speaking(_ core: BitteryCore) async throws -> BitteryCore {
		_ = try await core.request(requestJson: spelled(RuntimeRequest.setLanguage(language: .ofApp)))
		return core
	}

	private func handle(on core: BitteryCore, for observation: ObservationRequest, sink: Sink) throws -> CoreObservation {
		do {
			return try core.observe(observationJson: try spelled(observation), sink: sink)
		} catch {
			if code(of: error) == .storageUnavailable { leave(core) }
			throw error
		}
	}

	/// The next question opens a new one, which reads the databases again.
	private func leave(_ core: BitteryCore) {
		guard opening != nil else { return }
		opening = nil
		let before = closing
		closing = Task {
			await before?.value
			try? await core.shutdown()
		}
	}
}

/// Rust calls it on a thread that holds a lock: hand it on and return.
private final class Sink: ProjectionSink {
	private let frames: AsyncStream<String?>.Continuation

	init(_ frames: AsyncStream<String?>.Continuation) { self.frames = frames }

	func publish(projectionJson: String) { frames.yield(projectionJson) }

	func retract() { frames.yield(nil) }
}

private func spelled(_ value: some Encodable) throws -> String {
	String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
}

private func code(of error: any Error) -> RuntimeErrorCode {
	guard case .Refused(let code) = error as? CoreError else { return .invariantViolation }
	return RuntimeErrorCode(rawValue: code) ?? .invariantViolation
}
