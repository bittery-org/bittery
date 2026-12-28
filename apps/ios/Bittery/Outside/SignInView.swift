import SwiftUI
import UniformTypeIdentifiers

/// Its model ends with this page, and the keys that somebody typed end with it.
struct SignInView: View {
	let onForgotten: (Forgotten) -> Void
	/// Back to the Accounts that are here already.
	var onLeave: (() -> Void)?
	@State private var model: SignInModel

	init(
		core: any CoreClient, known: AccountDisplayIdentity?, needsAddress: Bool = false,
		onSignedIn: @escaping (String) -> Void, onForgotten: @escaping (Forgotten) -> Void, onLeave: (() -> Void)? = nil
	) {
		(self.onForgotten, self.onLeave) = (onForgotten, onLeave)
		_model = State(initialValue: SignInModel(core: core, known: known, needsAddress: needsAddress, onSignedIn: onSignedIn))
	}

	var body: some View {
		NavigationStack(path: $model.steps) {
			ServerStep(model: model)
				.navigationDestination(for: SignInStep.self) { step in
					Group {
						switch step {
						case .server: EmptyView()
						case .email: EmailStep(model: model)
						case .secretKey: SecretKeyStep(model: model, onForgotten: onForgotten)
						case .password: PasswordStep(model: model, onForgotten: onForgotten)
						}
					}
					.navigationBarBackButtonHidden(model.isWorking)
				}
				.toolbar {
					if let onLeave { ToolbarItem(placement: .topBarLeading) { Button(action: onLeave) { Text(.cancel) } } }
				}
		}
		.sensoryFeedback(.error, trigger: model.problem?.key) { _, now in now != nil }
	}
}

/// One question, its field, and the button below it.
private struct Step<Behind: View, Content: View>: View {
	let step: SignInStep
	let model: SignInModel
	let title: LocalizedStringResource
	let text: LocalizedStringResource
	@ViewBuilder var sheet: () -> Behind
	@ViewBuilder let content: () -> Content

	var body: some View {
		OutsidePage(serverHost: step == .server ? nil : model.serverHost) {
			if step == .server { Ended() }
			sheet()
			PageHead(title: title, text: text, step: (step.rawValue + 1, of: SignInStep.allCases.count))
			content()
		}
	}
}

extension EnvironmentValues {
	/// Why the Server opens the Account that was here no more. It can come after the page.
	@Entry var refusal: RuntimeErrorCode?
	/// Why nothing of the Account is here any more. Core first closes the Account and then says this.
	@Entry var ended: AccountWaitingReason?
}

/// Nobody did anything here, so the page has to say what happened.
private struct Ended: View {
	@Environment(\.ended) private var reason
	@Environment(\.refusal) private var refusal

	var body: some View {
		if let said { WhatHappened(title: said.title, text: said.text) }
	}

	private var said: (title: LocalizedStringResource?, text: LocalizedStringResource)? {
		if let refusal { return (nil, refusal.text) }
		return switch reason {
		case .deviceSignedOut: (.signedOutTitle, .signedOutText)
		case .removedFromTeam: (.leftTeamTitle, .leftTeamText)
		case .accountDeleted: (.goneAccountTitle, .goneAccountText)
		case .serverKeyMismatch: (nil, .errorServerKeyMismatch)
		case .reauthenticationRequired, .serverClosed, nil: nil
		}
	}
}

extension Step where Behind == EmptyView {
	init(
		step: SignInStep, model: SignInModel, title: LocalizedStringResource, text: LocalizedStringResource,
		@ViewBuilder content: @escaping () -> Content
	) {
		self.init(step: step, model: model, title: title, text: text, sheet: { EmptyView() }, content: content)
	}
}

private struct NextButton: View {
	let text: LocalizedStringResource
	let model: SignInModel
	var busy: LocalizedStringResource = .outsideWaiting

	var body: some View {
		Button { Task { await model.next() } } label: { Text(text) }
			.mainButton(busy: model.isWorking ? busy : nil)
			.padding(.top, 12)
	}
}

/// The first question of an app that did not come from a Server: where is it?
private struct ServerStep: View {
	@Bindable var model: SignInModel
	@Environment(\.look) private var look
	@State private var isScanning = false
	@State private var isChoosing = false

	var body: some View {
		page
			.question(isPresented: $isScanning) {
				CodeScanner(readsAddress: true) { code in
					let hasAddress = await model.readAddress(ofCode: code)
					if hasAddress { isScanning = false }
					return hasAddress
				}
			}
			.fileImporter(isPresented: $isChoosing, allowedContentTypes: [.pdf, .plainText]) { file in
				if case .success(let file) = file { Task { await model.readAddress(in: file) } }
			}
	}

	private var page: some View {
		Step(step: .server, model: model, title: .serverStepTitle, text: .mobileServerStep) {
			Field(label: .serverStepAddress, text: $model.address, placeholder: .serverStepPlaceholder, error: model.problem, isSecret: model.address.contains("#"))
				.keyboardType(.URL)
				.textInputAutocapitalization(.never)
				.submitLabel(.continue)
				.onSubmit { Task { await model.next() } }
				.disabled(model.isWorking)
			if model.needsConsent { ServerConsent(isAllowed: $model.allowsPlainHttp).padding(.top, 12) }
			if model.needsKeyConfirmation { ServerConsent(isAllowed: $model.confirmsKey, keyChange: true).padding(.top, 12) }
			NextButton(text: .outsideContinue, model: model, busy: .serverStepBusy)
				.disabled((model.needsConsent && !model.allowsPlainHttp) || (model.needsKeyConfirmation && !model.confirmsKey))
			HStack {
				QuietLink(.kitScan) { isScanning = true }
				Spacer()
				QuietLink(.kitOpenFile) { isChoosing = true }
			}
			.disabled(model.isWorking)
			.padding(.top, 4)
			if model.address.isEmpty {
				Text(.mobileServerStart).writing(.row).foregroundStyle(look.inkQuiet).padding(.top, 8)
			}
		}
	}
}

private struct ServerConsent: View {
	@Binding var isAllowed: Bool
	var keyChange = false
	@Environment(\.look) private var look

	var body: some View {
		Toggle(isOn: $isAllowed) {
			VStack(alignment: .leading, spacing: 0) {
				Text(keyChange ? LocalizedStringResource.serverConfirmKey : .authInsecureHttpConfirmationLabel).writing(.row.medium)
				Text(keyChange ? LocalizedStringResource.serverConfirmKeyText : .authInsecureHttpConfirmationDescription).writing(.small).foregroundStyle(look.inkSoft)
			}
		}
		.tint(look.main)
		.padding(.horizontal, 16)
		.padding(.vertical, 12)
		.surface(.inner, look.quiet)
	}
}

private struct EmailStep: View {
	@Bindable var model: SignInModel
	@Environment(\.look) private var look

	var body: some View {
		Step(step: .email, model: model, title: .signInTitle, text: .mobileSignInText) {
			Field(label: .signInEmail, text: $model.email, error: model.problem)
				.keyboardType(.emailAddress)
				.textContentType(.emailAddress)
				.textInputAutocapitalization(.never)
				.submitLabel(.continue)
				.onSubmit { Task { await model.next() } }
			NextButton(text: .outsideContinue, model: model)
			QuietLink(.serverStepOther, action: model.back).padding(.top, 4)
			Text(.mobileSignInNoAccount).writing(.row).foregroundStyle(look.inkQuiet).padding(.top, 8)
		}
	}
}

private struct SecretKeyStep: View {
	@Bindable var model: SignInModel
	let onForgotten: (Forgotten) -> Void
	@State private var isMissing = false

	var body: some View {
		Step(step: .secretKey, model: model, title: .signInKeyTitle, text: .signInKeyText) {
			KitPicture(asked: .secret, begins: model.keyBegins).padding(.horizontal, -36).padding(.top, -24).padding(.bottom, 12)
		} content: {
			KeyForm(
				kind: .secret, label: .kitSecretKey, key: $model.secretKey, begins: model.keyBegins, error: model.problem, isReading: model.isWorking,
				onCode: model.readCode, onFile: { file in Task { await model.readFile(file) } }, onNext: { Task { await model.next() } })
			QuietLink(.kitMissing) { isMissing = true }.padding(.top, 4)
			// Whoever still has the Recovery Key needs no Secret Key.
			QuietLink(.secretKeyLost) { onForgotten(model.forgotten) }
		}
		.question(isPresented: $isMissing) {
			Question(title: .kitMissingTitle, text: .kitMissingSignIn, confirm: .understood, onConfirm: { isMissing = false }) {}
		}
		.question(isPresented: Binding { model.otherKit != nil } set: { if !$0 { model.otherKit = nil } }) {
			if let other = model.otherKit { OtherKitQuestion(other: other, model: model) }
		}
	}
}

private struct OtherKitQuestion: View {
	let other: OtherKit
	let model: SignInModel
	@Environment(\.look) private var look

	var body: some View {
		Question(
			title: other.server == nil ? .kitOtherEmailTitle : .kitOtherServerTitle, confirm: .kitOtherUse, cancel: .cancel,
			onConfirm: model.useOtherKit
		) {
			Group {
				if let server = other.server { Text(.kitOtherServerText(kit: server, here: model.serverHost)) }
				if let email = other.email { Text(.kitOtherEmailText(kit: email, here: model.writtenEmail)) }
			}
			.writing(.row)
			.foregroundStyle(look.inkSoft)
		}
	}
}

private struct PasswordStep: View {
	@Bindable var model: SignInModel
	let onForgotten: (Forgotten) -> Void

	var body: some View {
		Step(step: .password, model: model, title: .signInPasswordTitle, text: .signInPasswordText(email: model.writtenEmail)) {
			Field(label: .masterPassword, text: $model.masterPassword, error: model.problem, isSecret: true)
				.submitLabel(.go)
				.onSubmit { Task { await model.next() } }
				.disabled(model.isWorking)
			NextButton(text: .signInAction, model: model, busy: .signInBusy)
			QuietLink(.masterPasswordForgot) { onForgotten(model.forgotten) }.disabled(model.isWorking).padding(.top, 4)
		}
	}
}
