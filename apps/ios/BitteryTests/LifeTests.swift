import Testing
import UIKit
@testable import Bittery

@MainActor
struct LifeTests {
	/// Looks at the clock only when the test says so.
	private actor SlowCore: CoreClient {
		private var waiting: [CheckedContinuation<Void, Never>] = []
		private(set) var looks = 0

		func request(_: RuntimeRequest) async -> RuntimeOutcome { .succeeded(.languageSet) }
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { .init { $0.finish() } }

		func wake() async -> Bool {
			looks += 1
			await withCheckedContinuation { waiting.append($0) }
			return true
		}

		func answer() { if !waiting.isEmpty { waiting.removeFirst().resume() } }
	}

	/// Writes down in which order it is asked.
	private actor Diary: CoreClient {
		private(set) var steps: [String] = []

		func write(_ step: String) { steps.append(step) }
		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			if case .appLeft(let awaitsAnswer) = request { write(awaitsAnswer ? "waits" : "left") }
			return .succeeded(.appLeft(locksInMs: nil))
		}
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { .init { $0.finish() } }
		func sleep() async { write("asleep") }
	}

	@Test func whatSomebodyWritesIsKeptBeforeCoreHearsThatTheyLeft() async {
		let (core, center) = (Diary(), NotificationCenter())
		let life = Life(core: core, center: center)
		life.writers[UUID()] = {
			try? await Task.sleep(for: .milliseconds(20))
			await core.write("kept")
		}
		// A face, the control centre or a question of the system. Nobody has left.
		center.post(name: UIScene.willDeactivateNotification, object: nil)
		center.post(name: UIScene.didActivateNotification, object: nil)
		try? await Task.sleep(for: .milliseconds(50))
		#expect(await core.steps.isEmpty)
		center.post(name: UIScene.didEnterBackgroundNotification, object: nil)
		#expect(await waits { await core.steps == ["kept", "left", "asleep"] })
	}

	private func waits(until isTrue: () async -> Bool) async -> Bool {
		for _ in 0..<200 {
			if await isTrue() { return true }
			try? await Task.sleep(for: .milliseconds(5))
		}
		return false
	}

	@Test func aSecondVisitWaitsForALookOfItsOwn() async {
		let (core, center) = (SlowCore(), NotificationCenter())
		let life = Life(core: core, center: center)
		life.hasContent = true
		func leave() {
			center.post(name: UIScene.willDeactivateNotification, object: nil)
			center.post(name: UIScene.didEnterBackgroundNotification, object: nil)
		}
		func comeBack() {
			center.post(name: UIScene.willEnterForegroundNotification, object: nil)
			center.post(name: UIScene.didActivateNotification, object: nil)
		}
		leave()
		comeBack()
		#expect(await waits { await core.looks == 1 })
		leave()
		await core.answer()
		try? await Task.sleep(for: .milliseconds(50))
		#expect(life.isCovered)
		comeBack()
		#expect(await waits { await core.looks == 2 })
		#expect(life.isCovered)
		await core.answer()
		#expect(await waits { !life.isCovered })
	}
}
