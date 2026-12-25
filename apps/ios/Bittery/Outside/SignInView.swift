import SwiftUI
import UniformTypeIdentifiers

/// Its model ends with this page, and the keys that somebody typed end with it.
struct SignInView: View {
	/// Back to the Accounts that are here already.
	var onLeave: (() -> Void)?
	@State private var model: SignInModel

	init(
		core: any CoreClient, known: AccountDisplayIdentity?, ended: AccountWaitingReason? = nil,
		onSignedIn: @escaping (String) -> Void, onLeave: (() -> Void)? = nil
	) {
		self.onLeave = onLeave
		_model = State(initialValue: SignInModel(core: core, known: known, ended: ended, onSignedIn: onSignedIn))
	}

	var body: some View {
		NavigationStack(path: $model.steps) {
			ServerStep(model: model)
				.navigationDestination(for: SignInStep.self) { step in
					Group {
						switch step {
						case .server: EmptyView()
						case .email: EmailStep(model: model)
						case .secretKey: SecretKeyStep(model: model)
						case .password: PasswordStep(model: model)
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
			if step == .server { Ended(reason: model.ended) }
			sheet()
			PageHead(title: title, text: text, step: (step.rawValue + 1, of: SignInStep.allCases.count))
			content()
		}
	}
}

extension EnvironmentValues {
	/// Why the Server opens the Account that was here no more. It can come after the page.
	@Entry var refusal: RuntimeErrorCode?
}

/// Nobody did anything here, so the page has to say what happened.
private struct Ended: View {
	let reason: AccountWaitingReason?
	@Environment(\.refusal) private var refusal
	@Environment(\.look) private var look

	var body: some View {
		if let said {
			VStack(alignment: .leading, spacing: 4) {
				if let title = said.title { Text(title).writing(.row.medium).accessibilityAddTraits(.isHeader) }
				Text(said.text).writing(.small).foregroundStyle(look.inkSoft)
			}
			.padding(16)
			.frame(maxWidth: .infinity, alignment: .leading)
			.surface(.inner, look.quiet)
			.padding(.bottom, 24)
		}
	}

	private var said: (title: LocalizedStringResource?, text: LocalizedStringResource)? {
		if let refusal { return (nil, refusal.text) }
		return switch reason {
		case .deviceSignedOut: (.signedOutTitle, .signedOutText)
		case .removedFromTeam: (.leftTeamTitle, .leftTeamText)
		case .accountDeleted: (.goneAccountTitle, .goneAccountText)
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
	@State private var isScanning = false
	@State private var isChoosing = false

	var body: some View {
		page
			.question(isPresented: $isScanning) {
				CodeScanner { code in
					let isKit = await model.readAddress(ofCode: code)
					if isKit { isScanning = false }
					return isKit
				}
			}
			.fileImporter(isPresented: $isChoosing, allowedContentTypes: [.pdf, .plainText]) { file in
				if case .success(let file) = file { Task { await model.readAddress(in: file) } }
			}
	}

	private var page: some View {
		Step(step: .server, model: model, title: .serverStepTitle, text: .serverStepText) {
			Field(label: .serverStepAddress, text: $model.address, placeholder: .serverStepPlaceholder, error: model.problem)
				.keyboardType(.URL)
				.textInputAutocapitalization(.never)
				.autocorrectionDisabled()
				.submitLabel(.continue)
				.onSubmit { Task { await model.next() } }
				.disabled(model.isWorking)
			if model.needsConsent { PlainHttpConsent(isAllowed: $model.allowsPlainHttp).padding(.top, 12) }
			NextButton(text: .outsideContinue, model: model, busy: .serverStepBusy)
				.disabled(model.needsConsent && !model.allowsPlainHttp)
			HStack {
				QuietLink(.kitScan) { isScanning = true }
				Spacer()
				QuietLink(.kitOpenFile) { isChoosing = true }
			}
			.disabled(model.isWorking)
			.padding(.top, 4)
		}
	}
}

private struct PlainHttpConsent: View {
	@Binding var isAllowed: Bool
	@Environment(\.look) private var look

	var body: some View {
		Toggle(isOn: $isAllowed) {
			VStack(alignment: .leading, spacing: 0) {
				Text(.authInsecureHttpConfirmationLabel).writing(.row.medium)
				Text(.authInsecureHttpConfirmationDescription).writing(.small).foregroundStyle(look.inkSoft)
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
		Step(step: .email, model: model, title: .signInTitle, text: .signInText) {
			Field(label: .signInEmail, text: $model.email, error: model.problem)
				.keyboardType(.emailAddress)
				.textContentType(.emailAddress)
				.textInputAutocapitalization(.never)
				.autocorrectionDisabled()
				.submitLabel(.continue)
				.onSubmit { Task { await model.next() } }
			NextButton(text: .outsideContinue, model: model)
			QuietLink(.serverStepOther, action: model.back).padding(.top, 4)
			Text(.signInNoAccount).writing(.row).foregroundStyle(look.inkQuiet).padding(.top, 8)
		}
	}
}

private struct SecretKeyStep: View {
	@Bindable var model: SignInModel
	@State private var isMissing = false
	@State private var isScanning = false
	@State private var isChoosing = false
	@Environment(\.look) private var look

	var body: some View {
		Step(step: .secretKey, model: model, title: .signInKeyTitle, text: .signInKeyText) {
			KitPicture(begins: model.keyBegins).padding(.horizontal, -36).padding(.top, -24).padding(.bottom, 12)
		} content: {
			if model.secretKey.isEmpty {
				scan(.kitScanSheet).mainButton()
				Text(.outsideOr).writing(.small).foregroundStyle(look.inkQuiet)
					.frame(maxWidth: .infinity)
					.padding(.vertical, 10)
			}
			KeyField(label: .kitSecretKey, kind: .secret, key: $model.secretKey, hint: hint, error: model.problem)
				.submitLabel(.continue)
				.onSubmit { Task { await model.next() } }
			VStack(spacing: 0) {
				Button { isChoosing = true } label: {
					Label { Text(.kitOpenFile) } icon: { Sign(.lucideFileUp, size: 16) }.frame(maxWidth: .infinity)
				}
				.bitteryButton(busy: model.isWorking ? .kitReadBusy : nil)
				if !model.secretKey.isEmpty { scan(.kitScan).bitteryButton() }
			}
			.padding(.top, 8)
			Button { Task { await model.next() } } label: { Text(.outsideContinue) }
				.mainButton()
				.disabled(missing > 0)
				.padding(.top, 8)
			QuietLink(.kitMissing) { isMissing = true }.padding(.top, 4)
		}
		.question(isPresented: $isScanning) {
			CodeScanner { code in
				let isKit = await model.readCode(code)
				if isKit { isScanning = false }
				return isKit
			}
		}
		.question(isPresented: $isMissing) {
			Question(title: .kitMissingTitle, text: .kitMissingSignIn, confirm: .understood, onConfirm: { isMissing = false }) {}
		}
		.question(isPresented: Binding { model.otherKit != nil } set: { if !$0 { model.otherKit = nil } }) {
			if let other = model.otherKit { OtherKitQuestion(other: other, model: model) }
		}
		.fileImporter(isPresented: $isChoosing, allowedContentTypes: [.pdf, .plainText]) { file in
			if case .success(let file) = file { Task { await model.readFile(file) } }
		}
		.sensoryFeedback(.success, trigger: missing == 0) { _, isComplete in isComplete }
	}

	private var missing: Int { PrintedKey.secret.missing(in: model.secretKey) }

	private var hint: LocalizedStringResource? {
		if model.secretKey.isEmpty { return model.keyBegins.map { .signInKeyBegins(hint: $0) } }
		return missing > 0 ? .uiKeyMissing(count: "\(missing)") : .uiKeyComplete
	}

	private func scan(_ text: LocalizedStringResource) -> some View {
		Button { isScanning = true } label: {
			Label { Text(text) } icon: { Sign(.lucideCamera, size: 16) }.frame(maxWidth: .infinity)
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

	var body: some View {
		Step(step: .password, model: model, title: .signInPasswordTitle, text: .signInPasswordText(email: model.writtenEmail)) {
			Field(label: .masterPassword, text: $model.masterPassword, error: model.problem, isSecret: true)
				.submitLabel(.go)
				.onSubmit { Task { await model.next() } }
				.disabled(model.isWorking)
			NextButton(text: .signInAction, model: model, busy: .signInBusy)
		}
	}
}
