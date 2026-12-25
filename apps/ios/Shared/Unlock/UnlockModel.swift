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
	var masterPassword = "" {
		didSet { if !masterPassword.isEmpty, masterPassword != oldValue, !isPaused, unlock != .working { unlock = .asking } }
	}
	/// What a face or a finger can open, if this Account is among them.
	private(set) var biometricIds: [String] = []
	/// It is set up on this Device, and not yet used for this Account.
	private(set) var couldUseBiometrics = false
	/// The periodic question for the master password.
	private(set) var isPasswordDue = false
	private(set) var unlock = Unlock.asking
	/// Something was changed elsewhere. Then the right password can fail, because the Secret Key here is the old one.
	var isSessionOver = false {
		// Core often finds out with the try that has just failed.
		didSet { if isSessionOver, case .refused(.unlockWrong, let times) = unlock { unlock = .refused(.unlockWrongEnded, times: times) } }
	}
	private var wrongTries = 0
	private var times = 0
	private var isPrompting = false
	private let core: any CoreClient
	private let accountId: String
	/// The Account is open. With the master password, others may open with the same one.
	private let onOpen: (String?) -> Void
	/// The Server opens this Account no more. The page goes, so somebody else says why.
	private let onRefused: (RuntimeErrorCode) -> Void
	private let wrong: LocalizedStringResource?

	/// `wrong` is what the page says about a wrong password, if it knows more than that.
	init(
		core: any CoreClient, accountId: String, wrong: LocalizedStringResource? = nil,
		onOpen: @escaping (String?) -> Void = { _ in }, onRefused: @escaping (RuntimeErrorCode) -> Void = { _ in }
	) {
		(self.core, self.accountId, self.wrong, self.onRefused, self.onOpen) = (core, accountId, wrong, onRefused, onOpen)
	}

	/// Whoever has begun to write wants to send what they wrote.
	var isWithBiometrics: Bool {
		guard !biometricIds.isEmpty, masterPassword.isEmpty else { return false }
		return unlock == .asking || (unlock == .working && isPrompting)
	}

	func readBiometrics(of accountIds: [String]) async {
		guard case .succeeded(.biometricAvailability(let accounts, let hardware, _)) =
			await core.request(.biometricAvailability(accountIds: accountIds))
		else { return }
		let own = accounts.first { $0.accountId == accountId }
		couldUseBiometrics = hardware.isEnrolled && own?.enabled == false
		isPasswordDue = own?.enabled == true && own?.failure == .passwordRequired
		let isUsable = own?.enabled == true && own?.failure == nil
		biometricIds = isUsable ? accounts.filter { $0.enabled && $0.failure == nil }.map(\.accountId) : []
	}

	func openWithBiometrics() async {
		if unlock == .working || isPaused || biometricIds.isEmpty { return }
		(unlock, isPrompting) = (.working, true)
		defer { isPrompting = false }
		let prompt = String(localized: .biometricPromptUnlockBittery)
		let answer = await core.request(.biometricUnlockAccounts(accountIds: biometricIds, promptMessage: prompt))
		switch answer {
		case .failed(let error): await failed(error)
		case .succeeded(.biometricUnlock(let accounts)):
			switch accounts.first(where: { $0.accountId == accountId })?.failure {
			case nil: onOpen(nil)
			case .cancelled: unlock = .asking
			case .passwordRequired:
				(biometricIds, isPasswordDue, unlock) = ([], true, .asking)
			case .some:
				biometricIds = []
				refuse(.unlockBiometricFailed)
			}
		case .succeeded: refuse(.mobileErrorUnexpected)
		}
	}

	var isPaused: Bool { if case .paused = unlock { true } else { false } }

	func open() async {
		if unlock == .working || isPaused { return }
		if masterPassword.isEmpty { return refuse(.masterPasswordMissing) }
		let written = masterPassword
		masterPassword = ""
		unlock = .working
		// The gate opens as soon as Core says so, and this page goes with it.
		switch await core.request(.quickUnlock(accountId: accountId, masterPassword: written)) {
		case .succeeded: onOpen(written)
		case .failed(let error): await failed(error)
		}
	}

	private func failed(_ error: RuntimeError) async {
		switch error.code {
		case .rateLimited where error.teamPageProblem?.retryAfterSeconds != nil:
			await pause(error.teamPageProblem?.retryAfterSeconds ?? 0)
		// A Lock was faster. The page stays what it is.
		case .cancelled: unlock = .asking
		case .credentialsRejected:
			wrongTries += 1
			refuse(wrong ?? (isSessionOver ? .unlockWrongEnded : wrongTries < Self.stubbornTries ? .unlockWrong : .unlockWrongAgain))
		case .accountLocked, .accountDeleted:
			onRefused(error.code)
			refuse(error.code.text)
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
