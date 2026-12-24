#if DEBUG
import Foundation

/// A Core of invented people, for previews and tests. Every master password but `falsch` opens it.
actor FakeCore: CoreClient {
	private var accounts: [AccountStatus]
	private var failure: RuntimeErrorCode?
	private(set) var requests: [RuntimeRequest] = []
	private var watchers: [UUID: AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation] = [:]

	init(accounts: [AccountStatus] = [.lena], failure: RuntimeErrorCode? = nil) {
		(self.accounts, self.failure) = (accounts, failure)
	}

	func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
		requests.append(request)
		return switch request {
		case .quickUnlock(_, "falsch"): .failed(RuntimeError(code: .credentialsRejected, message: ""))
		case .quickUnlock(let id, _), .biometricUnlock(let id, _): change(id, to: .unlocked)
		case .lock(let id): change(id, to: .locked)
		case .signOut(let id): change(id, to: .signedOut)
		case .inspectLocalData: .succeeded(.localData(accounts: []))
		case .resetLocalData: reset()
		default: .failed(RuntimeError(code: .connectionRequired, message: ""))
		}
	}

	nonisolated func observe(_ observation: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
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
