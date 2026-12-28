#if DEBUG
import Foundation

/// A Core of invented people, for previews and tests. Every master password but `falsch` opens it.
actor FakeCore: CoreClient {
	private var accounts: [AccountStatus]
	private var failure: RuntimeErrorCode?
	private(set) var requests: [RuntimeRequest] = []
	private var withBiometrics: Set<String>
	private var lockAfter: [String: String] = [:]
	private var reentryAfter = "2592000000"
	/// The system makes no key, although it knows a face.
	private let makesNoKey: Bool
	/// What the next face does.
	private let faceFailure: BiometricFailure?
	private var watchers: [UUID: AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation] = [:]

	init(
		accounts: [AccountStatus] = [.lena], failure: RuntimeErrorCode? = nil, withBiometrics: Set<String> = [],
		faceFailure: BiometricFailure? = nil, makesNoKey: Bool = false
	) {
		self.makesNoKey = makesNoKey
		(self.accounts, self.failure) = (accounts, failure)
		(self.withBiometrics, self.faceFailure) = (withBiometrics, faceFailure)
	}

	func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
		requests.append(request)
		return switch request {
		case .quickUnlock(_, "falsch"): .failed(RuntimeError(code: .credentialsRejected, message: ""))
		case .quickUnlock(let id, _): change(id, to: .unlocked)
		case .biometricUnlockAccounts(let ids, _): openAll(ids)
		case .biometricAvailability(let ids): biometrics(of: ids)
		case .lock(let id): change(id, to: .locked)
		case .removeAccount(let id): remove(id)
		case .localSecuritySettings(let id), .setInactivityTimeout(let id, _): settings(of: id, request)
		case .setMasterPasswordReentryPeriod(let period): setReentry(period)
		case .setBiometricEnabled(let id, let isOn): enable(id, isOn)
		case .readServerRoutes: .succeeded(.serverRoutes(origins: []))
		case .changeServerRoute(_, let address, let remove): .succeeded(.serverRoutes(origins: remove ? [] : [address]))
		case .inspectLocalData: .succeeded(.localData(accounts: []))
		case .resetLocalData: reset()
		default: .failed(RuntimeError(code: .connectionRequired, message: ""))
		}
	}

	nonisolated func observe(_ observation: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
		guard case .runtimeStatus = observation else { return AsyncThrowingStream { _ in } }
		let (stream, watcher) = AsyncThrowingStream.makeStream(of: RuntimeProjection?.self)
		Task { await watch(watcher) }
		return stream
	}

	private func watch(_ watcher: AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation) {
		if let failure { return watcher.finish(throwing: CoreFailure(code: failure)) }
		watchers[UUID()] = watcher
		watcher.yield(status)
	}

	private var status: RuntimeProjection {
		.runtimeStatus(RuntimeStatusProjection(accountId: nil, accounts: accounts, closed: false, revision: "1"))
	}

	private func change(_ id: String, to access: AccountAccessState) -> RuntimeOutcome {
		for index in accounts.indices where accounts[index].accountId == id { accounts[index].access = access }
		watchers.values.forEach { $0.yield(status) }
		return .succeeded(.accessChanged(access: access, accountId: id))
	}

	private func openAll(_ ids: [String]) -> RuntimeOutcome {
		let opened = ids.map { BiometricAccountUnlock(accountId: $0, failure: withBiometrics.contains($0) ? faceFailure : .notEnabled) }
		for account in opened where account.failure == nil { _ = change(account.accountId, to: .unlocked) }
		return .succeeded(.biometricUnlock(accounts: opened))
	}

	private func biometrics(of ids: [String]) -> RuntimeOutcome {
		let accounts = ids.map {
			BiometricAccountAvailability(accountId: $0, enabled: withBiometrics.contains($0), failure: withBiometrics.contains($0) ? nil : .notEnabled)
		}
		return .succeeded(
			.biometricAvailability(
				accounts: accounts, hardware: BiometricHardware(hasHardware: true, isEnrolled: true, kind: nil),
				masterPasswordReentryPeriodMs: reentryAfter))
	}

	private func enable(_ id: String, _ isOn: Bool) -> RuntimeOutcome {
		// Only an open Account has the key that a face will release.
		if isOn, accounts.first(where: { $0.accountId == id })?.access != .unlocked { return .failed(RuntimeError(code: .authenticationRequired, message: "")) }
		let isOnNow = isOn && !makesNoKey
		if isOnNow { withBiometrics.insert(id) } else { withBiometrics.remove(id) }
		return .succeeded(.biometricEnabled(accountId: id, enabled: isOnNow))
	}

	private func settings(of id: String, _ request: RuntimeRequest) -> RuntimeOutcome {
		if case .setInactivityTimeout(_, let time) = request { lockAfter[id] = time }
		return .succeeded(
			.localSecuritySettings(accountId: id, inactivityTimeoutMs: lockAfter[id] ?? "600000", masterPasswordReentryPeriodMs: reentryAfter))
	}

	private func setReentry(_ period: String) -> RuntimeOutcome {
		reentryAfter = period
		return .succeeded(.masterPasswordReentryPeriod(periodMs: period))
	}

	private func remove(_ id: String) -> RuntimeOutcome {
		accounts.removeAll { $0.accountId == id }
		watchers.values.forEach { $0.yield(status) }
		return .succeeded(.teardown(failures: [], scope: .account(accountId: id), status: .complete))
	}

	private func reset() -> RuntimeOutcome {
		failure = nil
		return .succeeded(.localDataReset)
	}
}

extension AccountStatus {
	static let lena = AccountStatus(
		access: .locked,
		accountId: "lena",
		displayIdentity: AccountDisplayIdentity(
			email: "lena@brandt.example",
			name: "Lena Brandt",
			secretKeyHint: "A3-",
			serverUrl: "https://bittery.brandt.example",
			teamAvatarUrl: nil,
			teamName: "Familie Brandt"
		),
		replicaRevision: "1"
	)
}
#endif
