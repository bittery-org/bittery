import Observation

/// What is set for this Device. Core keeps it, and what somebody chose shows at once.
@MainActor @Observable
final class DeviceSettingsModel {
	private static let minute = 60_000
	private static let day = 24 * 60 * minute
	static let never = -1
	/// As soon as somebody leaves the app.
	static let onLeaving = 0
	static let periods = [14, 30, 60, 90].map { $0 * day }

	private(set) var lockAfter: Int?
	private(set) var reentryAfter: Int?
	private(set) var routes: [String]?
	private(set) var hasBiometrics = false
	private(set) var isEnrolled = false
	private(set) var usesBiometrics = false
	private(set) var isWorking = false
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages) {
		(self.core, self.accountId, self.messages) = (core, accountId, messages)
	}

	/// Whatever was chosen elsewhere stands among the others.
	var lockTimes: [Int] {
		let usual = [5, 10, 30, 60].map { $0 * Self.minute }
		guard let lockAfter, lockAfter > 0, !usual.contains(lockAfter) else { return usual + [Self.never] }
		return (usual + [lockAfter]).sorted() + [Self.never]
	}

	static func minutes(_ time: Int) -> Int { time / minute }
	static func days(_ period: Int) -> Int { period / day }

	func read() async {
		take(await core.request(.localSecuritySettings(accountId: accountId)))
		take(await core.request(.biometricAvailability(accountIds: [accountId])))
		if case .succeeded(.serverRoutes(let origins)) = await core.request(.readServerRoutes(accountId: accountId)) { routes = origins }
	}

	func route(from code: String) async -> String? {
		guard case .succeeded(.serverCodeRead(let address)) = await core.request(.readServerCode(text: code)) else { return nil }
		return address
	}

	func changeRoute(_ address: String, remove: Bool) async -> Bool {
		guard !isWorking else { return false }
		isWorking = true
		defer { isWorking = false }
		let answer = await core.request(.changeServerRoute(accountId: accountId, address: address, remove: remove))
		switch answer {
		case .succeeded(.serverRoutes(let origins)):
			routes = origins
			messages.say(remove ? .privateRouteRemoved : .privateRouteVerified)
			return true
		case .failed(let error):
			messages.problem(error.code == .authenticationUnavailable ? .privateRouteInvalid : error.text)
		default: break
		}
		return false
	}

	func lock(after time: Int) async {
		let before = lockAfter
		lockAfter = time
		let answer = await core.request(.setInactivityTimeout(accountId: accountId, timeoutMs: "\(time)"))
		if !take(answer) { lockAfter = before }
	}

	func askAgain(after period: Int) async {
		let before = reentryAfter
		reentryAfter = period
		if !take(await core.request(.setMasterPasswordReentryPeriod(periodMs: "\(period)"))) { reentryAfter = before }
	}

	func useBiometrics(_ isOn: Bool) async {
		if isWorking { return }
		isWorking = true
		defer { isWorking = false }
		usesBiometrics = isOn
		if !take(await core.request(.setBiometricEnabled(accountId: accountId, enabled: isOn))) { usesBiometrics = !isOn }
		// Core answers what counts now, and the system may have refused to make the key.
		else if usesBiometrics != isOn { messages.problem(.errorNotApplied) }
	}

	/// `AccountStatus` says it from then on.
	func loadIcons(_ isWanted: Bool) async { take(await core.request(.setWebsiteIcons(accountId: accountId, isOn: isWanted))) }

	/// Answers whether it worked, and says it if not.
	@discardableResult
	private func take(_ answer: RuntimeOutcome) -> Bool {
		switch answer {
		case .failed(let error):
			if error.code != .cancelled { messages.problem(error.text) }
			return false
		case .succeeded(.localSecuritySettings(_, let lock, let reentry)):
			(lockAfter, reentryAfter) = (Int(lock), Int(reentry))
		case .succeeded(.biometricAvailability(let accounts, let hardware, _)):
			(hasBiometrics, isEnrolled) = (hardware.hasHardware, hardware.isEnrolled)
			usesBiometrics = accounts.first { $0.accountId == accountId }?.enabled == true
		case .succeeded(.masterPasswordReentryPeriod(let period)): reentryAfter = Int(period)
		case .succeeded(.biometricEnabled(_, let isOn)): usesBiometrics = isOn
		case .succeeded: break
		}
		return true
	}
}
