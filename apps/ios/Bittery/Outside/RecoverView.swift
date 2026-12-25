import SwiftUI

/// Forgot the master password: email, code, Recovery Key, a new password, a new kit. Its model ends with this page, and
/// the keys that somebody typed end with it.
struct RecoverView: View {
	let onLeave: () -> Void
	let onRecovered: (_ accountId: String) -> Void
	/// Without an Account this Device could not open it.
	let onDone: (_ accountId: String?) -> Void
	private let core: any CoreClient
	@State private var model: RecoverModel

	init(
		core: any CoreClient, who: Forgotten, onLeave: @escaping () -> Void, onRecovered: @escaping (_ accountId: String) -> Void,
		onDone: @escaping (_ accountId: String?) -> Void
	) {
		(self.core, self.onLeave, self.onRecovered, self.onDone) = (core, onLeave, onRecovered, onDone)
		_model = State(initialValue: RecoverModel(core: core, who: who))
	}

	var body: some View {
		NavigationStack(path: $model.steps) {
			Group { if model.sendsMail { email } else { withoutMail } }
				.toolbar {
					ToolbarItem(placement: .topBarLeading) { Button(action: onLeave) { Text(.cancel) }.disabled(model.isWorking) }
				}
				.navigationDestination(for: RecoverStep.self) { step in
					Group {
						switch step {
						case .email: EmptyView()
						case .code: code
						case .recoveryKey: recoveryKey
						case .password: password
						case .kit: if let recovered = model.recovered { KitStep(core: core, who: model.who, email: model.address, recovered: recovered, onDone: onDone) }
						}
					}
					// The old password is worth nothing any more, so nobody goes back behind the new one.
					.navigationBarBackButtonHidden(model.isWorking || step == .kit)
				}
		}
		.task { await model.open() }
		.onDisappear { model.leave() }
		.onChange(of: model.recovered?.accountId) { _, accountId in if let accountId { onRecovered(accountId) } }
		.sensoryFeedback(.error, trigger: model.problem?.key) { _, now in now != nil }
	}

	private func page<Content: View>(
		_ step: RecoverStep, _ title: LocalizedStringResource, _ text: LocalizedStringResource, @ViewBuilder content: @escaping () -> Content
	) -> some View {
		OutsidePage(serverHost: hostOf(model.who.serverUrl)) {
			if step == .recoveryKey { KitPicture(asked: .recovery).padding(.horizontal, -36).padding(.top, -24).padding(.bottom, 12) }
			if step == .email, let ended = model.ended { WhatHappened(title: ended.title, text: ended.text) }
			PageHead(title: title, text: text, step: (step.rawValue + 1, of: RecoverStep.allCases.count))
			content()
		}
	}

	private var withoutMail: some View {
		MessagePage(sign: .lucideMail, title: .recoverNoMailTitle, text: .recoverNoMailText) {
			Button(action: onLeave) { Text(.uiBack) }.mainButton()
		}
	}

	private var email: some View {
		page(.email, .masterPasswordForgot, .recoverEmailText) {
			Field(label: .signInEmail, text: $model.email, error: model.problem)
				.keyboardType(.emailAddress)
				.textContentType(.emailAddress)
				.textInputAutocapitalization(.never)
				.submitLabel(.send)
				.onSubmit(sendCode)
				.disabled(model.isWorking)
			main(.recoverEmailAction, busy: .recoverEmailBusy, sendCode)
		}
	}

	private var code: some View {
		page(.code, .recoverCodeTitle, .recoverCodeText(email: model.address)) {
			Field(
				label: .recoverCode,
				text: Binding { model.code } set: { model.code = String($0.filter { ("0"..."9").contains($0) }.prefix(RecoverModel.codeLength)) },
				hint: model.isSentAgain ? .recoverCodeSentAgain : nil, error: model.problem, writing: .secret
			)
			.keyboardType(.numberPad)
			.textContentType(.oneTimeCode)
			// Nothing is left to do after the last digit.
			.onChange(of: model.code) { if model.code.count == RecoverModel.codeLength { check() } }
			main(.outsideContinue, busy: .recoverCodeBusy, check).disabled(model.code.count != RecoverModel.codeLength)
			QuietLink(.recoverCodeAgain) { Task { await model.sendAgain() } }.disabled(model.isWorking).padding(.top, 4)
		}
	}

	private var recoveryKey: some View {
		page(.recoveryKey, .recoverKeyTitle, .recoverKeyText) {
			KeyForm(
				kind: .recovery, label: .kitRecoveryKey, key: $model.recoveryKey, error: model.problem, isReading: model.isWorking,
				onCode: model.readCode, onFile: { file in Task { await model.readFile(file) } }, onNext: model.takeKey)
		}
	}

	private var password: some View {
		page(.password, .recoverPasswordTitle, .recoverPasswordText) {
			VStack(spacing: 12) {
				Field(label: .passwordNew, text: $model.password, hint: .passwordNewHint, error: model.problem, isSecret: true)
				// Nobody can look at a hidden field, so a slip has to be found in another way.
				Field(label: .passwordAgain, text: $model.again, error: model.isNotTheSame ? .passwordNotTheSame : nil, isSecret: true)
					.submitLabel(.go)
					.onSubmit(recover)
			}
			.disabled(model.isWorking)
			main(.recoverPasswordAction, busy: .recoverPasswordBusy, recover)
		}
	}

	private func main(_ text: LocalizedStringResource, busy: LocalizedStringResource, _ action: @escaping () -> Void) -> some View {
		Button(action: action) { Text(text) }.mainButton(busy: model.isWorking ? busy : nil).padding(.top, 12)
	}

	private func sendCode() { Task { await model.sendCode() } }
	private func check() { Task { await model.checkCode() } }
	private func recover() { Task { await model.recover() } }
}

/// The only time that the new keys are shown.
private struct KitStep: View {
	let core: any CoreClient
	let who: Forgotten
	let email: String
	let recovered: Recovered
	let onDone: (_ accountId: String?) -> Void
	@State private var sheet: NewSheet?
	@State private var isAsking = true
	@State private var isSaved = false

	var body: some View {
		OutsidePage {
			PageHead(
				title: .kitTitleNew, text: recovered.accountId == nil ? .recoverDoneSignIn : .recoverDone,
				step: (RecoverStep.allCases.count, of: RecoverStep.allCases.count))
			VStack(alignment: .leading, spacing: 16) {
				if recovered.accountId == nil { newSecretKey }
				else if isAsking { Spinner().frame(maxWidth: .infinity) }
				else { NewKit(model: model, owner: email, sheet: sheet) { onDone(recovered.accountId) } }
			}
		}
		.task {
			guard isAsking, recovered.accountId != nil else { return }
			sheet = try? await model.prepareSheet(.recoveryKey, with: recovered.masterPassword).get()
			isAsking = false
		}
	}

	/// The Account is closed here, so there is no Recovery Key yet. Without this sheet nobody could sign in any more.
	@ViewBuilder private var newSecretKey: some View {
		let kit = EmergencyKit(email: email, recoveryKey: nil, secretKey: recovered.secretKey, serverUrl: who.serverUrl)
		KitKeys(kit: kit)
		SaveKitButton(model: model, kit: kit, owner: email, isSaved: false, isBusy: false) { isSaved = true }
		if isSaved { Button { onDone(nil) } label: { Text(.signInAction) }.bitteryButton(.normal, .wide) }
	}

	private var model: AccountModel { AccountModel(core: core, accountId: recovered.accountId ?? "", messages: Messages()) }
}
