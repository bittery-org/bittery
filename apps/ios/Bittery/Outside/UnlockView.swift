import SwiftUI

/// Somebody Bittery knows. The list sleeps below.
struct UnlockView: View {
	let account: AccountStatus
	@State private var model: UnlockModel
	@State private var greeting: LocalizedStringResource
	@Environment(\.dynamicTypeSize) private var typeSize

	init(core: any CoreClient, account: AccountStatus) {
		self.account = account
		_model = State(initialValue: UnlockModel(core: core, accountId: account.accountId))
		// It stays what it was when the page came: nobody wants a headline that changes on its own.
		_greeting = State(initialValue: Self.greeting(account.displayName))
	}

	var body: some View {
		OutsidePage(serverUrl: account.displayIdentity?.serverUrl) {
			// Large text needs the place where the list sleeps.
			if typeSize <= .xxLarge {
				GeometryReader { page in
					SleepingRows().padding(.horizontal, 32).padding(.top, page.size.height * 0.62)
				}
			}
		} content: {
			VStack(spacing: 0) {
				Avatar(name: account.displayName, size: 72, writing: .title).padding(.bottom, 20)
				Text(greeting).writing(.hero).accessibilityAddTraits(.isHeader)
				Said(unlock: model.unlock, hasEnded: account.waitingReason == .reauthenticationRequired)
				PasswordField(password: $model.masterPassword) { submit() }
					.disabled(model.isPaused)
					.opacity(model.isPaused ? 0.5 : 1)
				Button(action: submit) { Text(.unlockAction) }
					.bitteryButton(.main, .wide, busy: model.unlock == .working ? .unlockBusy : nil)
					.disabled(model.isPaused)
					.padding(.top, 12)
				ViewThatFits {
					HStack(spacing: 12) { links }
					VStack(spacing: 0) { links }
				}
				.padding(.top, 6)
			}
			.multilineTextAlignment(.center)
			.frame(maxWidth: .infinity)
		}
		.sensoryFeedback(trigger: model.unlock) { _, now in
			if case .refused = now { .error } else { nil }
		}
	}

	@ViewBuilder private var links: some View {
		QuietLink(.masterPasswordForgot) {}
		QuietLink(.unlockOtherAccount) {}
	}

	private func submit() { Task { await model.open() } }

	private static func greeting(_ name: String) -> LocalizedStringResource {
		guard let first = name.split(separator: " ").first.map(String.init) else { return .unlockLocked }
		return switch Calendar.current.component(.hour, from: .now) {
		case 5...10: .unlockGreetingMorning(name: first)
		case 18...: .unlockGreetingEvening(name: first)
		default: .unlockGreeting(name: first)
		}
	}
}

/// One line under the name: that it is locked, or what went wrong.
private struct Said: View {
	/// A longer pause is shown in minutes.
	private static let shownInSeconds = 90
	let unlock: Unlock
	let hasEnded: Bool
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 0) {
			Text(sentence)
			// Not part of what is read out, or VoiceOver would count along.
			if case .paused(let seconds) = unlock {
				Text(seconds > Self.shownInSeconds ? .unlockPauseMinutes(minutes: "\((seconds + 59) / 60)") : .unlockPauseSeconds(seconds: "\(seconds)"))
					.monospacedDigit()
			}
		}
		.writing(.row)
		.foregroundStyle(isProblem ? look.dangerInk : look.inkQuiet)
		.frame(minHeight: 22)
		.padding(.top, 4)
		.padding(.bottom, 28)
		.onChange(of: spoken) {
			if unlock != .asking, unlock != .working {
				AccessibilityNotification.Announcement(String(localized: sentence)).post()
			}
		}
	}

	private var isProblem: Bool {
		switch unlock {
		case .refused, .paused: true
		default: false
		}
	}

	/// The same for every second of a pause.
	private var spoken: Unlock { if case .paused = unlock { .paused(secondsLeft: 0) } else { unlock } }

	private var sentence: LocalizedStringResource {
		switch unlock {
		case .refused(let problem, _): problem
		case .paused: .unlockPause
		case .rested: .unlockPauseOver
		case .asking, .working: hasEnded ? .unlockSessionEnded : .unlockLocked
		}
	}
}

private struct PasswordField: View {
	@Binding var password: String
	let onSubmit: () -> Void
	@FocusState private var isFocused: Bool
	@Environment(\.look) private var look

	var body: some View {
		SecureField(text: $password, prompt: Text(.masterPassword).foregroundStyle(look.inkQuiet)) { Text(.masterPassword) }
			.writing(.row)
			.multilineTextAlignment(.leading)
			.focused($isFocused)
			.submitLabel(.go)
			.onSubmit(onSubmit)
			.padding(.horizontal, 20)
			.frame(minHeight: 56)
			.surface(.capsule, look.well, isFocused ? look.shadowWell + [edge] : look.shadowWell)
			.contentShape(.capsule)
			.onTapGesture { isFocused = true }
	}

	/// The page asks for nothing else, so the field needs no coloured ring.
	private var edge: Layer { Layer(isInner: false, x: 0, y: 0, blur: 0, spread: 1, color: look.lineStrong) }
}
