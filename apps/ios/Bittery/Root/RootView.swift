import SwiftUI

/// The gate. Unlocking is no place somebody can go back to, so the places that were open wait behind it and
/// are there again afterwards.
struct RootView: View {
	let core: any CoreClient
	let life: Life
	@State private var model: RootModel
	@State private var places = PlacesOfAccounts()
	@State private var opened: OpenedFiles
	@AppStorage(Colors.key) private var colors = Colors.system
	@Environment(\.scenePhase) private var scenePhase

	init(core: any CoreClient, activeAccount: any ActiveAccount, life: Life) {
		(self.core, self.life) = (core, life)
		let (model, opened) = (RootModel(core: core, activeAccount: activeAccount), OpenedFiles(core: core))
		model.onLeave = opened.forget
		(_model, _opened) = (State(initialValue: model), State(initialValue: opened))
	}

	var body: some View {
		ZStack {
			switch model.root {
			case .loading: NavigationStack { WaitingPage() }.transition(.opacity)
			case .brokenStorage: NavigationStack { BrokenStorageView(core: core, onRetry: model.retry) }.transition(.opacity)
			case .stopped(let code):
				NavigationStack { MessagePage(sign: .lucideTriangleAlert, title: .outsideStoppedTitle, text: code.text) {} }
					.transition(.opacity)
			case .signIn(let account):
				SignInView(
					core: core, known: account?.displayIdentity, ended: account?.waitingReason, onSignedIn: model.show,
					onForgotten: model.startRecovery, onLeave: model.needsAddress ? { model.enterAddress(false) } : model.others.first.map { other in { model.show(other.accountId) } }
				)
				.environment(\.refusal, model.refusal)
				.transition(.opacity)
			case .addAccount:
				SignInView(core: core, known: nil, onSignedIn: model.show, onForgotten: model.startRecovery, onLeave: { model.addAccount(false) })
					.transition(.opacity)
			case .recover(let who):
				RecoverView(core: core, who: who, onLeave: { model.endRecovery() }, onDone: model.recovered).transition(.opacity)
			case .unlock(let account):
				NavigationStack { UnlockView(core: core, account: account, root: model) { opened(account, with: $0) } }
					.id(account.accountId)
					.transition(.opacity)
			case .main(let account):
				MainView(core: core, account: account, root: model, places: places[account.accountId], messages: model.messages, opened: opened)
					.id(account.accountId)
					.transition(.opacity)
			}
		}
		.animation(.easeOut(duration: Sizes.durationSlow), value: model.root)
		.showing(model.messages)
		.modifier(Signals(core: core, onTouch: model.noteActivity))
		.preferredColorScheme(colors.scheme)
		.onChange(of: scenePhase) { _, phase in model.note(phase) }
		.onAppear { life.onStale = model.retry }
		.task(id: model.tries) { await model.watch() }
		.onChange(of: model.root, initial: true) { _, root in
			life.hasContent = root.hasSecrets
			// Whoever signs in anew begins at the beginning.
			let here = model.accounts.filter { $0.access != .signedOut }.map(\.accountId)
			places.forget(allBut: here)
			if !model.accounts.isEmpty || root == .signIn(nil) {
				VaultMemory.forget(allBut: here)
				Task { await Suggestions.shared.forget(allBut: Set(here)) }
			}
		}
	}

	/// One password or one face can open several. Nobody may believe that it was all of them.
	private func opened(_ account: AccountStatus, with masterPassword: String?) {
		AccessibilityNotification.Announcement(String(localized: .unlockDone)).post()
		Task {
			let locked = if let masterPassword {
				await model.openOthers(besides: account.accountId, masterPassword: masterPassword)
			} else {
				model.others.filter { $0.access == .locked }
			}
			if locked.isEmpty { return }
			model.messages.say(.accountsStillLocked(names: locked.map(model.label).joined(separator: ", ")))
		}
	}
}
