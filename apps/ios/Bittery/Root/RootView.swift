import SwiftUI

/// The gate. Unlocking is no place somebody can go back to, so the places that were open wait behind it and
/// are there again afterwards.
struct RootView: View {
	let core: any CoreClient
	let cover: Cover
	@State private var model: RootModel
	@State private var places = Places()

	init(core: any CoreClient, activeAccount: any ActiveAccount, cover: Cover) {
		(self.core, self.cover) = (core, cover)
		_model = State(initialValue: RootModel(core: core, activeAccount: activeAccount))
	}

	var body: some View {
		ZStack {
			switch model.root {
			case .loading: WaitingPage().transition(.opacity)
			case .brokenStorage: BrokenStorageView(core: core, onRetry: model.retry).transition(.opacity)
			case .stopped(let code):
				MessagePage(sign: .lucideTriangleAlert, title: .outsideStoppedTitle, text: code.text) {}.transition(.opacity)
			case .signIn: ServerStep().transition(.opacity)
			case .unlock(let account):
				UnlockView(core: core, account: account).id(account.accountId).transition(.opacity)
			case .main(let account): MainView(account: account, places: places).transition(.opacity)
			}
		}
		.animation(.easeOut(duration: Sizes.durationSlow), value: model.root)
		.task(id: model.tries) { await model.watch() }
		.onChange(of: model.root, initial: true) { _, root in
			if case .main = root { cover.isNeeded = true } else { cover.isNeeded = false }
			if case .signIn = root { places = Places() }
		}
	}
}
