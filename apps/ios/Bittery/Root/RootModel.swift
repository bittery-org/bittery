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
	/// Somebody has forgotten their master password.
	case recover(Forgotten)
	case unlock(AccountStatus)
	case main(AccountStatus)
}

extension Root {
	/// The keys that somebody types or gets there are as good as what lies behind the gate.
	var hasSecrets: Bool {
		switch self {
		case .main, .recover, .signIn, .addAccount: true
		default: false
		}
	}

	var openAccount: String? { if case .main(let account) = self { account.accountId } else { nil } }
}

@MainActor @Observable
final class RootModel {
	private(set) var root = Root.loading {
		didSet {
			if root.openAccount == oldValue.openAccount { return }
			onLeave()
			if oldValue.openAccount == nil { return }
			messages = messages.next()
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
	/// Where "cancel" leads: to an Account that is still here, or else to one that somebody can sign in to again.
	var wayBack: AccountStatus? { others.first { $0.access != .signedOut } ?? others.first { $0.waitingReason != .accountDeleted } }

	var lockedIds: [String] { accounts.filter { $0.access == .locked }.map(\.accountId).sorted() }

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

	func endRecovery() {
		forgotten = nil
		decide()
	}

	/// With the Account that is open now. Without one this Device could not open it, and somebody signs in.
	func recovered(_ accountId: String?) {
		forgotten = nil
		if let accountId { show(accountId) } else { addAccount() }
		messages.say(.recoverDone)
	}

	/// Somebody has read what became of the Account in sight, and goes back to one that is still here.
	func leaveEnded() async {
		guard let wayBack, let ended = active else { return }
		show(wayBack.accountId)
		// Nobody can sign in there again, so its name would only stand in the way.
		if ended.waitingReason == .accountDeleted { _ = await core.request(.removeAccount(accountId: ended.accountId)) }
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

	/// It goes on when somebody looks at the other Account meanwhile. Only a Lock ends it.
	func move(_ item: ItemProjection, to vault: WritableVaultProjection) async {
		guard let target = accounts.first(where: { $0.accountId == vault.accountId }) else { return }
		let (title, name) = (item.data.title, label(of: target))
		messages.say(.itemMovingToAccount(title: title, account: name), stays: true)
		let request = RuntimeRequest.moveItemToAccount(
			accountId: item.accountId, itemId: item.itemId, targetAccountId: vault.accountId, targetVaultId: vault.vaultId)
		switch await core.request(request) {
		// The page of the lock names no Item.
		case .succeeded: if root.openAccount != nil { messages.say(.itemMovedToAccount(title: title, vault: vault.name, account: name)) }
		case .failed(let error) where error.code == .cancelled: messages.problem(.itemMoveInterrupted, namesNothing: true)
		case .failed(let error): messages.problem(error.text)
		}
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
