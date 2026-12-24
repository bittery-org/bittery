import Observation

/// What the whole app is about at this moment. Everything else lies behind it.
enum Root: Equatable {
	case loading
	/// What is stored here cannot be read.
	case brokenStorage
	case stopped(RuntimeErrorCode)
	/// No Account on this Device, or one that needs its Secret Key again.
	case signIn(AccountStatus?)
	case unlock(AccountStatus)
	case main(AccountStatus)
}

@MainActor @Observable
final class RootModel {
	private(set) var root = Root.loading
	/// Changes when somebody wants to try again, and then the storage is opened anew.
	private(set) var tries = 0
	private let core: any CoreClient
	private let activeAccount: any ActiveAccount

	init(core: any CoreClient, activeAccount: any ActiveAccount) {
		(self.core, self.activeAccount) = (core, activeAccount)
	}

	func retry() { tries += 1 }

	func watch() async {
		root = .loading
		do {
			for try await projection in core.observe(.runtimeStatus(accountId: nil)) {
				guard case .runtimeStatus(let status)? = projection else { continue }
				root = shown(status)
			}
		} catch let failure as CoreFailure {
			root = failure.code == .storageUnavailable ? .brokenStorage : .stopped(failure.code)
		} catch {
			root = .stopped(.invariantViolation)
		}
	}

	private func shown(_ status: RuntimeStatusProjection) -> Root {
		if status.closed { return .stopped(.runtimeClosed) }
		guard let account = status.accounts.active(activeAccount.id) else { return .signIn(nil) }
		return switch account.access {
		case .signedOut: .signIn(account)
		case .locked: .unlock(account)
		case .unlocked: .main(account)
		}
	}
}
