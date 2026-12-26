import SwiftUI

/// Somebody Bittery knows. The list sleeps below.
struct UnlockView: View {
	let account: AccountStatus
	let core: any CoreClient
	let root: RootModel
	@State private var isLeaving = false
	@Environment(\.look) private var look
	@State private var model: UnlockModel
	@State private var greeting: LocalizedStringResource
	@Environment(\.dynamicTypeSize) private var typeSize

	init(core: any CoreClient, account: AccountStatus, root: RootModel, onOpen: @escaping (String?) -> Void) {
		(self.core, self.account, self.root) = (core, account, root)
		_model = State(initialValue: UnlockModel(core: core, accountId: account.accountId, onOpen: onOpen, onRefused: root.noteRefusal))
		// It stays what it was when the page came: nobody wants a headline that changes on its own.
		_greeting = State(initialValue: Self.greeting(account.displayName))
	}

	var body: some View {
		OutsidePage(serverHost: account.displayIdentity.map { hostOf($0.serverUrl) }) {
			// Large text needs the place where the list sleeps.
			if typeSize <= .xxLarge {
				GeometryReader { page in
					SleepingRows().padding(.horizontal, 32).padding(.top, page.size.height * 0.62)
				}
			}
		} content: {
			form
		}
		.question(isPresented: $isLeaving) { LogOutQuestion(core: core, account: account) }
		// Once for each visit. The prompt itself makes the app inactive, so that must not count as one.
		.task(id: root.visits) {
			guard UIApplication.shared.applicationState != .background else { return }
			await model.readBiometrics(of: root.accounts.map(\.accountId))
			// It must not end with this page: the page goes as soon as Core says that the Account is open.
			if !root.wasLockedByHand, model.isWithBiometrics { Task { await model.openWithBiometrics() } }
		}
		.onChange(of: account.waitingReason, initial: true) { _, reason in model.isSessionOver = reason == .reauthenticationRequired }
		.sensoryFeedback(trigger: model.unlock) { _, now in
			if case .refused = now { .error } else { nil }
		}
	}

	private var form: some View {
		VStack(spacing: 0) {
			UnlockForm(model: model, name: account.displayName, title: greeting, rest: rest)
			ViewThatFits {
				HStack(spacing: 28) { links }
				VStack(spacing: 0) { links }
			}
			.padding(.top, 6)
		}
		.multilineTextAlignment(.center)
		.frame(maxWidth: .infinity)
	}

	@ViewBuilder private var links: some View {
		QuietLink(.masterPasswordForgot) {
			guard let who = account.displayIdentity else { return }
			root.startRecovery(Forgotten(serverUrl: who.serverUrl, email: who.email, allowsPlainHttp: who.serverUrl.hasPrefix("http://")))
		}
		Menu {
			Section { OtherAccounts(model: root) } header: { if !root.others.isEmpty { Text(.accountsOther) } }
			Button(role: .destructive) { isLeaving = true } label: {
				Label { Text(.accountRemoveHere) } icon: { Image(.lucideLogOut) }
			}
		} label: {
			Text(.unlockOtherAccount).writing(.small.quiet).foregroundStyle(look.inkQuiet)
				.padding(.horizontal, 8)
				.frame(minHeight: 44)
				.contentShape(.rect)
		}
		.tint(look.ink)
		.padding(.horizontal, -8)
	}

	private var rest: LocalizedStringResource {
		if account.waitingReason == .reauthenticationRequired { return .unlockSessionEnded }
		if let state = account.offline?.onLockPage { return state }
		if model.isPasswordDue { return .unlockPasswordDue(way: Biometrics.name) }
		return model.isWithBiometrics ? .unlockBiometricText(way: Biometrics.name) : .unlockLocked
	}

	private static func greeting(_ name: String) -> LocalizedStringResource {
		guard let first = name.split(separator: " ").first.map(String.init) else { return .unlockLocked }
		return switch Calendar.current.component(.hour, from: .now) {
		case 5...10: .unlockGreetingMorning(name: first)
		case 18...: .unlockGreetingEvening(name: first)
		default: .unlockGreeting(name: first)
		}
	}
}
