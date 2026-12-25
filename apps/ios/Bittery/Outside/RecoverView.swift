import SwiftUI

/// Forgot the master password: email, code, Recovery Key, a new password, a new kit. Its model ends with this page, and
/// the keys that somebody typed end with it.
struct RecoverView: View {
	let onLeave: () -> Void
	private let core: any CoreClient
	@State private var model: RecoverModel
	@State private var isSaving = false
	@Environment(\.look) private var look

	init(core: any CoreClient, who: Forgotten, onLeave: @escaping () -> Void, onDone: @escaping (_ accountId: String?) -> Void) {
		(self.core, self.onLeave) = (core, onLeave)
		_model = State(initialValue: RecoverModel(core: core, who: who, onDone: onDone))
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
						case .kit: kit
						}
					}
					.navigationBarBackButtonHidden(model.isWorking)
				}
		}
		.task { await model.open() }
		.onDisappear { model.leave() }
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
				onCode: model.readCode, onFile: { file in Task { await model.readFile(file) } }, onNext: { Task { await model.takeKey() } })
		}
	}

	private var password: some View {
		page(.password, .recoverPasswordTitle, .recoverPasswordText) {
			VStack(spacing: 12) {
				Field(label: .passwordNew, text: $model.password, hint: .passwordNewHint, error: model.problem, isSecret: true)
				// Nobody can look at a hidden field, so a slip has to be found in another way.
				Field(label: .passwordAgain, text: $model.again, error: model.isNotTheSame ? .passwordNotTheSame : nil, isSecret: true)
					.submitLabel(.go)
					.onSubmit(model.takePassword)
			}
			main(.outsideContinue, busy: .outsideWaiting, model.takePassword)
		}
	}

	/// The only time that the new keys are shown. Once they are saved they can count.
	@ViewBuilder private var kit: some View {
		if model.isSaved {
			page(.kit, .kitCheckTitle, .kitCheckText) {
				LastCharactersField(typed: $model.lastCharacters, problem: model.problem).onSubmit(checkKit)
				main(.kitOpen, busy: .recoverPasswordBusy, checkKit)
				HStack {
					QuietLink(.kitDownloadAgain) { isSaving = true }
					Spacer()
					QuietLink(.later) { Task { await model.recover() } }
				}
				.disabled(model.isWorking)
				.padding(.top, 4)
			}
			.savesKit(isPresented: $isSaving, kit: model.kit, owner: model.address, core: core, onSaved: model.noteSaved)
		} else if let kit = model.kit {
			page(.kit, .kitTitleNew, .kitTextNew) {
				KitKeys(kit: kit)
				main(.kitDownload, busy: .kitDownloadBusy) { isSaving = true }
				Text(.kitNote).writing(.small).foregroundStyle(look.inkQuiet).padding(.top, 12)
			}
			.savesKit(isPresented: $isSaving, kit: kit, owner: model.address, core: core, onSaved: model.noteSaved)
		}
	}

	private func main(_ text: LocalizedStringResource, busy: LocalizedStringResource, _ action: @escaping () -> Void) -> some View {
		Button(action: action) { Text(text) }.mainButton(busy: model.isWorking ? busy : nil).padding(.top, 12)
	}

	private func sendCode() { Task { await model.sendCode() } }
	private func check() { Task { await model.checkCode() } }
	private func checkKit() { Task { await model.check() } }
}
