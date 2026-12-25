import SwiftUI

/// Who it is, and the way to open what they have: a face, a finger or the master password.
struct UnlockForm: View {
	@Bindable var model: UnlockModel
	let name: String
	let title: LocalizedStringResource
	/// What stands there while nothing is wrong.
	let rest: LocalizedStringResource

	var body: some View {
		VStack(spacing: 0) {
			Avatar(name: name, size: 72, writing: .title).padding(.bottom, 20)
			Text(title).writing(.hero).accessibilityAddTraits(.isHeader)
			Said(unlock: model.unlock, rest: rest)
			PasswordField(password: $model.masterPassword) { submit() }
				.disabled(model.isPaused)
				.opacity(model.isPaused ? 0.5 : 1)
			openButton.padding(.top, 12)
		}
		.multilineTextAlignment(.center)
		.frame(maxWidth: .infinity)
	}

	private var openButton: some View {
		Button { model.isWithBiometrics ? prompt() : submit() } label: {
			if model.isWithBiometrics {
				Label { Text(verbatim: Biometrics.name) } icon: { Sign(Biometrics.sign, size: 18) }
			} else {
				Text(.unlockAction)
			}
		}
		.mainButton(busy: model.unlock == .working ? .unlockBusy : nil)
		.disabled(model.isPaused)
	}

	private func submit() { Task { await model.open() } }
	private func prompt() { Task { await model.openWithBiometrics() } }
}

/// One line under the name: that it is locked, or what went wrong.
private struct Said: View {
	/// A longer pause is shown in minutes.
	private static let shownInSeconds = 90
	let unlock: Unlock
	/// What stands there while nothing is wrong.
	let rest: LocalizedStringResource
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 0) {
			Text(sentence).fixedSize(horizontal: false, vertical: true)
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
		case .asking, .working: rest
		}
	}
}

struct PasswordField: View {
	@Binding var password: String
	let onSubmit: () -> Void
	@FocusState private var isFocused: Bool
	@Environment(\.look) private var look

	var body: some View {
		SecureField(text: $password, prompt: Text(.masterPassword).foregroundStyle(look.inkQuiet)) { Text(.masterPassword) }
			.accessibilityLabel(Text(.masterPassword))
			.masterPassword()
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
