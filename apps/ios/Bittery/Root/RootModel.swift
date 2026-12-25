import SwiftUI

/// What the whole app is about at this moment. Everything else lies behind it.
enum Root: Equatable {
	case loading
	/// What is stored here cannot be read.
	case brokenStorage
	case stopped(RuntimeErrorCode)
	/// No Account on this Device, or one that needs its Secret Key again.
	case signIn(AccountStatus?)
	/// One more Account beside those that are here.
	case addAccount
	/// Somebody has forgotten their master password. It stays until the new kit is saved, also when the Account is open by then.
	case recover(Forgotten)
	case unlock(AccountStatus)
	case main(AccountStatus)
}

extension Root {
	/// The new keys after a recovery are as good as what lies behind the gate.
	var hasSecrets: Bool {
		switch self {
		case .main, .recover: true
		default: false
		}
	}

	fileprivate var openAccount: String? { if case .main(let account) = self { account.accountId } else { nil } }
}

@MainActor @Observable
final class RootModel {
	private(set) var root = Root.loading {
		didSet {
			if root.openAccount == oldValue.openAccount { return }
			onLeave()
			if oldValue.openAccount == nil { return }
			messages.end()
			messages = Messages()
		}
	}
	/// Those of the Account that is open end with it.
	private(set) var messages = Messages()
	/// Comes with every Lock and whenever another Account opens. No page can miss it, whatever lies above it.
	var onLeave: () -> Void = {}
	private(set) var accounts: [AccountStatus] = []
	/// Changes when somebody wants to try again, and then the storage is opened anew.
	private(set) var tries = 0
	/// Whoever locked by hand does not want to be asked for their face at once.
	private(set) var wasLockedByHand = false
	/// The Accounts that refused the master password of another one. Each wrong attempt counts at their Server,
	/// so nobody tries it a second time on its own.
	private var refusing: Set<String> = []
	private var isAdding = false
	private var forgotten: Forgotten?
	/// Why the Server opens the Account in sight no more.
	private(set) var refusal: RuntimeErrorCode?
	/// The Server has a new address, and somebody is about to enter it. Everything of the Account stays here.
	private(set) var needsAddress = false
	private let core: any CoreClient
	private let activeAccount: any ActiveAccount

	init(core: any CoreClient, activeAccount: any ActiveAccount) {
		(self.core, self.activeAccount) = (core, activeAccount)
	}

	var active: AccountStatus? { accounts.active(activeAccount.id) }
	var others: [AccountStatus] { accounts.filter { $0.accountId != active?.accountId } }

	func retry() { tries += 1 }

	func show(_ accountId: String) {
		activeAccount.id = accountId
		(isAdding, needsAddress, refusal) = (false, false, nil)
		decide()
	}

	/// This Device forgets the Account, too, and then there is nobody else to say it.
	func noteDeleted() { messages.say(.accountDeleted) }

	func noteRefusal(_ code: RuntimeErrorCode) { refusal = code }

	func addAccount(_ isAdding: Bool = true) {
		self.isAdding = isAdding
		decide()
	}

	func startRecovery(_ who: Forgotten) {
		forgotten = who
		decide()
	}

	/// From here on it is the Account in sight, also if the app ends before the kit is saved.
	func noteRecovered(_ accountId: String) { activeAccount.id = accountId }

	/// With the Account that is open now. Without one somebody signs in, or goes on as before.
	func endRecovery(_ accountId: String? = nil) {
		forgotten = nil
		if let accountId { show(accountId) } else { decide() }
	}

	func enterAddress(_ needsAddress: Bool = true) {
		self.needsAddress = needsAddress
		decide()
	}

	/// Somebody uses the app. Only the Account in sight counts: Core remembers one last use, and how long that
	/// Account may stay open holds for all of them.
	func noteActivity() async {
		guard let active, active.access == .unlocked else { return }
		_ = await core.request(.recordActivity(accountId: active.accountId, kind: .interaction))
	}

	/// Locks every open Account of this Device.
	func lock() async {
		wasLockedByHand = true
		for account in accounts where account.access == .unlocked {
			_ = await core.request(.lock(accountId: account.accountId))
		}
	}

	/// How often somebody came back to the app.
	private(set) var visits = 0
	private var hasLeft = false

	func note(_ phase: ScenePhase) {
		if phase == .background { (hasLeft, wasLockedByHand) = (true, false) }
		if phase == .active, hasLeft { (hasLeft, visits) = (false, visits + 1) }
	}

	/// Opens the other Accounts that have the same master password, and says who is still locked.
	func openOthers(besides accountId: String, masterPassword: String) async -> [AccountStatus] {
		let ids = locked(besides: accountId).map(\.accountId).filter { !refusing.contains($0) }
		if !ids.isEmpty,
			case .succeeded(.accountsUnlocked(let answers)) =
				await core.request(.quickUnlockAccounts(accountIds: ids, masterPassword: masterPassword))
		{
			for answer in answers where answer.failure == .credentialsRejected { refusing.insert(answer.accountId) }
			return locked(besides: accountId).filter { account in
				answers.first { $0.accountId == account.accountId }?.failure != nil || refusing.contains(account.accountId)
			}
		}
		return locked(besides: accountId)
	}

	/// The address of the person, and the Server too when the address alone would not tell.
	func label(of account: AccountStatus) -> String {
		guard let identity = account.displayIdentity else { return "" }
		let hasTwin = accounts.contains { $0.accountId != account.accountId && $0.displayIdentity?.email == identity.email }
		return hasTwin ? "\(identity.email), \(hostOf(identity.serverUrl))" : identity.email
	}

	func watch() async {
		root = .loading
		do {
			for try await projection in core.observe(.runtimeStatus(accountId: nil)) {
				guard case .runtimeStatus(let status)? = projection else { continue }
				accounts = status.accounts
				if status.closed { root = .stopped(.runtimeClosed) } else { decide() }
			}
		} catch let failure as CoreFailure {
			root = failure.code == .storageUnavailable ? .brokenStorage : .stopped(failure.code)
		} catch {
			root = .stopped(.invariantViolation)
		}
	}

	private func locked(besides accountId: String) -> [AccountStatus] {
		accounts.filter { $0.accountId != accountId && $0.access == .locked }
	}

	private func decide() {
		if let forgotten { return root = .recover(forgotten) }
		if isAdding, !accounts.isEmpty { return root = .addAccount }
		if needsAddress, let active { return root = .signIn(active) }
		root = switch active?.access {
		case nil, .signedOut: .signIn(active)
		case .locked: active.map(Root.unlock) ?? .signIn(nil)
		case .unlocked: active.map(Root.main) ?? .signIn(nil)
		}
	}
}
