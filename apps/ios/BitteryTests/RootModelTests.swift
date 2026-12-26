import Foundation
import Testing
@testable import Bittery

@MainActor
struct RootModelTests {
	private final class Pointer: ActiveAccount {
		var id: String?
		init(_ id: String? = nil) { self.id = id }
	}

	/// Waits until the model shows it. The time limit of the test ends a wait in vain.
	private func shows(_ root: Root, _ model: RootModel) async {
		while model.root != root, !Task.isCancelled { await Task.yield() }
		#expect(model.root == root)
	}

	private func watching(_ core: FakeCore, _ id: String? = nil, _ check: (RootModel) async -> Void) async {
		let model = RootModel(core: core, activeAccount: Pointer(id))
		let watch = Task { await model.watch() }
		await check(model)
		watch.cancel()
	}

	private var open: AccountStatus {
		var lena = AccountStatus.lena
		lena.access = .unlocked
		return lena
	}

	@Test(.timeLimit(.minutes(1))) func aLockedAccountOpensAndLocksAgain() async {
		let core = FakeCore()
		await watching(core) { model in
			await shows(.unlock(.lena), model)
			_ = await core.request(.quickUnlock(accountId: "lena", masterPassword: "richtig"))
			await shows(.main(open), model)
			_ = await core.request(.lock(accountId: "lena"))
			await shows(.unlock(.lena), model)
		}
	}

	@Test(.timeLimit(.minutes(1))) func aLockTakesAwayWhatIsOpenWhateverLiesAboveThePage() async {
		let core = FakeCore()
		await watching(core) { model in
			var left = 0
			model.onLeave = { left += 1 }
			await shows(.unlock(.lena), model)
			_ = await core.request(.quickUnlock(accountId: "lena", masterPassword: "richtig"))
			await shows(.main(open), model)
			let before = left
			_ = await core.request(.lock(accountId: "lena"))
			await shows(.unlock(.lena), model)
			#expect(left == before + 1)
		}
	}

	@Test(.timeLimit(.minutes(1))) func anAnswerAfterTheLockNamesNothingOnTheLockPage() async {
		let core = FakeCore()
		await watching(core) { model in
			_ = await core.request(.quickUnlock(accountId: "lena", masterPassword: "richtig"))
			await shows(.main(open), model)
			let messages = model.messages
			messages.say(.itemSaved(title: "Shop"))
			#expect(model.messages.shown != nil)
			_ = await core.request(.lock(accountId: "lena"))
			await shows(.unlock(.lena), model)
			messages.say(.itemTrashed(title: "Shop"))
			#expect(model.messages.shown == nil && messages.shown == nil)
		}
	}

	@Test func anAccountThatTheServerRefusesLeavesAReason() async {
		let model = RootModel(core: FakeCore(), activeAccount: Pointer("lena"))
		let unlock = UnlockModel(core: Refusing(), accountId: "lena", onRefused: model.noteRefusal)
		unlock.masterPassword = "richtig"
		await unlock.open()
		#expect(model.refusal == .accountLocked)
		model.show("lena")
		#expect(model.refusal == nil)
	}

	private actor Refusing: CoreClient {
		func request(_: RuntimeRequest) async -> RuntimeOutcome { .failed(RuntimeError(code: .accountLocked, message: "")) }
		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { await self.request(request) }
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { AsyncThrowingStream { _ in } }
	}

	@Test(.timeLimit(.minutes(1))) func withoutAnAccountSomebodySignsIn() async {
		await watching(FakeCore(accounts: [])) { await shows(.signIn(nil), $0) }
	}

	@Test(.timeLimit(.minutes(1))) func thePointerChoosesAndOneThatIsGoneCountsAsNone() async {
		var jonas = open
		jonas.accountId = "jonas"
		let core = FakeCore(accounts: [.lena, jonas])
		await watching(core, "jonas") { await shows(.main(jonas), $0) }
		await watching(core, "gone") { await shows(.unlock(.lena), $0) }
		// Somebody would have to sign in to the first one.
		jonas.access = .signedOut
		await watching(FakeCore(accounts: [jonas, .lena]), "gone") { await shows(.unlock(.lena), $0) }
	}

	/// Two of them have ended. "Cancel" must not lead from one to the other.
	@Test(.timeLimit(.minutes(1))) func theWayBackLeadsToAnAccountThatIsStillHere() async {
		func ended(_ id: String, _ reason: AccountWaitingReason?) -> AccountStatus {
			var account = AccountStatus.lena
			(account.accountId, account.access, account.waitingReason) = (id, .signedOut, reason)
			return account
		}
		let (nora, jonas) = (ended("nora", .accountDeleted), ended("jonas", nil))
		await watching(FakeCore(accounts: [nora, jonas, .lena]), "nora") { model in
			await shows(.signIn(nora), model)
			await model.leaveEnded()
			await shows(.unlock(.lena), model)
		}
		// Without one, to the other that can be signed in to again. The deleted one goes.
		await watching(FakeCore(accounts: [nora, jonas]), "nora") { model in
			await shows(.signIn(nora), model)
			await model.leaveEnded()
			await shows(.signIn(jonas), model)
			#expect(model.wayBack == nil)
		}
	}

	@Test(.timeLimit(.minutes(1))) func brokenStorageIsToldApartAndCanComeBack() async {
		let core = FakeCore(failure: .storageUnavailable)
		await watching(core) { await shows(.brokenStorage, $0) }
		_ = await core.request(.resetLocalData)
		await watching(core) { await shows(.unlock(.lena), $0) }
	}

	@Test(.timeLimit(.minutes(1))) func anotherAccountCanBeAddedAndLeftAlone() async {
		await watching(FakeCore()) { model in
			await shows(.unlock(.lena), model)
			model.addAccount()
			#expect(model.root == .addAccount)
			model.addAccount(false)
			#expect(model.root == .unlock(.lena))
		}
	}

	/// The Account opens before the page has said so.
	@Test(.timeLimit(.minutes(1))) func aRecoveryStaysUntilItIsDoneAlsoWhenTheAccountIsOpen() async {
		let who = Forgotten(serverUrl: "https://bittery.brandt.example", email: "lena@brandt.example", allowsPlainHttp: false)
		await watching(FakeCore(accounts: [open])) { model in
			await shows(.main(open), model)
			model.startRecovery(who)
			#expect(model.root == .recover(who) && model.root.hasSecrets && Root.addAccount.hasSecrets && Root.signIn(nil).hasSecrets)
			model.recovered("lena")
			#expect(model.root == .main(open))
			#expect(model.messages.shown?.text.key == LocalizedStringResource.recoverDone.key)
			model.startRecovery(who)
			model.endRecovery()
			#expect(model.root == .main(open))
		}
	}

	/// Two open Accounts, and a move that takes until the test says how it ends.
	private actor MovingCore: CoreClient {
		private let accounts: [AccountStatus]
		private(set) var asked: RuntimeRequest?
		private var waiting: CheckedContinuation<RuntimeOutcome, Never>?
		private var watcher: AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation?

		init(_ accounts: [AccountStatus]) { self.accounts = accounts }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			asked = request
			return await withCheckedContinuation { waiting = $0 }
		}

		func end(_ outcome: RuntimeOutcome) { waiting?.resume(returning: outcome) }

		/// Core ends the move with the Lock.
		func lock() {
			show(accounts.map { account in
				var account = account
				account.access = .locked
				return account
			})
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			let (stream, watcher) = AsyncThrowingStream.makeStream(of: RuntimeProjection?.self)
			Task { await watch(watcher) }
			return stream
		}

		private func watch(_ watcher: AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation) {
			self.watcher = watcher
			show(accounts)
		}

		private func show(_ accounts: [AccountStatus]) {
			watcher?.yield(.runtimeStatus(RuntimeStatusProjection(accountId: nil, accounts: accounts, closed: false, revision: "1")))
		}
	}

	private func moving(_ check: (RootModel, MovingCore, Task<Void, Never>) async -> Void) async {
		var jonas = open
		jonas.accountId = "jonas"
		jonas.displayIdentity?.email = "jonas@kern.example"
		let core = MovingCore([open, jonas])
		let model = RootModel(core: core, activeAccount: Pointer("lena"))
		let watch = Task { await model.watch() }
		await shows(.main(open), model)
		let target = WritableVaultProjection(
			accountId: "jonas", color: .blue, members: [], name: "Work", role: .member, vaultId: "work", vaultType: .team)
		let move = Task { await model.move(.shop, to: target) }
		while await core.asked == nil, !Task.isCancelled { await Task.yield() }
		#expect(await core.asked == .moveItemToAccount(accountId: "lena", itemId: "shop", targetAccountId: "jonas", targetVaultId: "work"))
		#expect(model.messages.shown?.text == .itemMovingToAccount(title: "Shop", account: "jonas@kern.example") && model.messages.shown?.stays == true)
		await check(model, core, move)
		watch.cancel()
	}

	@Test(.timeLimit(.minutes(1))) func aMoveGoesOnWhileSomebodyLooksAtTheOtherAccount() async {
		await moving { model, core, move in
			model.show("jonas")
			await core.end(.succeeded(.itemMovedToAccount(accountId: "jonas", itemId: "copy")))
			await move.value
			#expect(model.messages.shown?.text == .itemMovedToAccount(title: "Shop", vault: "Work", account: "jonas@kern.example"))
		}
	}

	@Test(.timeLimit(.minutes(1))) func aMoveThatALockHasEndedSaysSoAndNamesNothing() async {
		// Core ends the move with the Lock, and either of the two can be here first.
		for isLockFirst in [true, false] {
			await moving { model, core, move in
				if isLockFirst { await core.lock() } else { await core.end(.failed(RuntimeError(code: .cancelled, message: ""))) }
				if isLockFirst { while model.root.openAccount != nil, !Task.isCancelled { await Task.yield() } } else { await move.value }
				if isLockFirst { await core.end(.failed(RuntimeError(code: .cancelled, message: ""))) } else { await core.lock() }
				await move.value
				while model.root.openAccount != nil, !Task.isCancelled { await Task.yield() }
				#expect(model.messages.shown?.text == .itemMoveInterrupted && model.messages.shown?.isProblem == true, "the Lock first: \(isLockFirst)")
			}
		}
		await moving { model, core, move in
			await core.lock()
			while model.root.openAccount != nil, !Task.isCancelled { await Task.yield() }
			await core.end(.succeeded(.itemMovedToAccount(accountId: "jonas", itemId: "copy")))
			await move.value
			#expect(model.messages.shown == nil)
		}
	}

	@Test func aVaultThatTwoOpenAccountsShareStandsThereOnce() {
		func of(_ accountId: String, _ vaultId: String) -> WritableVaultProjection {
			WritableVaultProjection(accountId: accountId, color: .blue, members: [], name: vaultId, role: .member, vaultId: vaultId, vaultType: .team)
		}
		let family = VaultProjection(color: .blue, keyRotationDue: false, members: [], name: "family", role: .owner, vaultId: "family", vaultType: .team)
		let writable = [of("lena", "lenas"), of("lena", "family"), of("jonas", "family"), of("jonas", "lenas"), of("jonas", "work"), of("mila", "work")]
		#expect(elsewhere(.shop, here: [family], writable) == [of("jonas", "work"), of("mila", "work")])
	}

	@Test func onlyTheBackgroundCountsAsLeaving() {
		let model = RootModel(core: FakeCore(), activeAccount: Pointer())
		// What the prompt for a face does.
		model.note(.inactive)
		model.note(.active)
		#expect(model.visits == 0)
		model.note(.background)
		model.note(.active)
		#expect(model.visits == 1)
	}

	@Test(.timeLimit(.minutes(1))) func onlyTheAccountInSightIsNotedAsUsed() async {
		var jonas = open
		jonas.accountId = "jonas"
		let core = FakeCore(accounts: [open, jonas])
		await watching(core, "jonas") { model in
			await shows(.main(jonas), model)
			await model.noteActivity()
			#expect(await core.requests == [.recordActivity(accountId: "jonas", kind: .interaction)])
			_ = await core.request(.lock(accountId: "jonas"))
			while model.active?.access != .locked, !Task.isCancelled { await Task.yield() }
			await model.noteActivity()
			#expect(await core.requests.count == 2)
		}
	}
}

extension ItemProjection {
	fileprivate static let shop = ItemProjection(
		accountId: "lena", changedBy: .you, createdAt: "", data: .login(data: PublicLoginItemData(title: "Shop")), favorite: false, itemId: "shop",
		status: .authoritative, updatedAt: "", vaultId: "lenas")
}
