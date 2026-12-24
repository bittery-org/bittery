import Foundation

enum Unlock: Equatable {
	case asking
	case working
	/// `times` tells the same sentence apart when it is said again.
	case refused(LocalizedStringResource, times: Int)
	case paused(secondsLeft: Int)
	case rested
}

@MainActor @Observable
final class UnlockModel {
	/// From here on it is probably no slip of the finger.
	private static let stubbornTries = 3

	/// Only here, and only until it is sent.
	var masterPassword = ""
	private(set) var unlock = Unlock.asking
	private var wrongTries = 0
	private var times = 0
	private let core: any CoreClient
	private let accountId: String

	init(core: any CoreClient, accountId: String) {
		(self.core, self.accountId) = (core, accountId)
	}

	var isPaused: Bool { if case .paused = unlock { true } else { false } }

	func open() async {
		if unlock == .working || isPaused { return }
		if masterPassword.isEmpty { return refuse(.masterPasswordMissing) }
		let request = RuntimeRequest.quickUnlock(accountId: accountId, masterPassword: masterPassword)
		masterPassword = ""
		unlock = .working
		// The gate opens as soon as Core says so, and this page goes with it.
		if case .failed(let error) = await core.request(request) { await failed(error) }
	}

	private func failed(_ error: RuntimeError) async {
		switch error.code {
		case .rateLimited where error.teamPageProblem?.retryAfterSeconds != nil:
			await pause(error.teamPageProblem?.retryAfterSeconds ?? 0)
		// A Lock was faster. The page stays what it is.
		case .cancelled: unlock = .asking
		case .credentialsRejected:
			wrongTries += 1
			refuse(wrongTries < Self.stubbornTries ? .unlockWrong : .unlockWrongAgain)
		default: refuse(error.code.text)
		}
	}

	private func refuse(_ problem: LocalizedStringResource) {
		times += 1
		unlock = .refused(problem, times: times)
	}

	/// The clock decides, because an app in the background sleeps.
	private func pause(_ seconds: Int) async {
		let clock = ContinuousClock()
		let end = clock.now.advanced(by: .seconds(seconds))
		while case let left = clock.now.duration(to: end), left > .zero {
			unlock = .paused(secondsLeft: Int((left / .seconds(1)).rounded(.up)))
			try? await clock.sleep(for: min(left, .milliseconds(250)))
			if Task.isCancelled { return }
		}
		unlock = .rested
	}
}
