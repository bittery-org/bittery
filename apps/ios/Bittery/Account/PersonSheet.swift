import SwiftUI

/// The name and the address of the person.
struct PersonSheet: View {
	let model: AccountModel
	let owner: String
	let email: String
	let isTravelling: Bool
	@State private var newName: String
	@State private var newEmail: String
	@State private var masterPassword = ""
	@State private var code = ""
	/// It is on its way to the new address.
	@State private var isCodeSent = false
	@State private var isAsking = false
	@State private var problem: (field: Int, text: LocalizedStringResource)?
	@State private var isBusy = false
	@State private var sheet: NewSheet?
	@Environment(\.dismiss) private var dismiss

	init(model: AccountModel, owner: String, email: String, isTravelling: Bool) {
		(self.model, self.owner, self.email, self.isTravelling) = (model, owner, email, isTravelling)
		(_newName, _newEmail) = (State(initialValue: owner), State(initialValue: email))
	}

	private var address: String { newEmail.trimmingCharacters(in: .whitespaces).lowercased() }
	private var isNewEmail: Bool { address != email.lowercased() }

	var body: some View {
		if let sheet {
			AccountSheet(title: .kitTitleNew, isHeld: true) { NewKit(model: model, owner: owner, sheet: sheet) { dismiss() } }
		} else {
			AccountSheet(title: isCodeSent ? .recoverCodeTitle : .settingEdit, isBusy: isBusy) { if isCodeSent { codeForm } else { form } }
				.question(isPresented: $isAsking) {
					Question(
						title: .emailQuestion(email: address), text: .emailQuestionText, confirm: .emailChange, cancel: .cancel, busy: isBusy ? .saving : nil,
						onConfirm: { Task { await changeEmail(nil) } }
					) {}
				}
		}
	}

	@ViewBuilder private var form: some View {
		Field(label: .signUpName, text: $newName, error: said(0)).textContentType(.name)
		Field(label: .signInEmail, text: $newEmail, hint: isTravelling ? .travelFirstEmail : .signUpEmailHint, error: said(1))
			.keyboardType(.emailAddress).textInputAutocapitalization(.never).disabled(isTravelling)
		if isNewEmail {
			Field(label: .masterPassword, text: $masterPassword, error: said(2), isSecret: true).onSubmit { Task { await save() } }
			Paragraph(.settingKitEnds)
		}
		Button { Task { await save() } } label: { Text(.save) }.bitteryButton(.main, .wide, busy: isBusy ? .saving : nil)
			.onChange(of: [newName, newEmail, masterPassword]) { problem = nil }
	}

	@ViewBuilder private var codeForm: some View {
		Paragraph(.recoverCodeText(email: address))
		Field(label: .emailCode, text: $code, error: said(3)).keyboardType(.numberPad).textContentType(.oneTimeCode)
			.onChange(of: code) { problem = nil }
		Button { Task { await changeEmail(code) } } label: { Text(.emailChange) }.bitteryButton(.main, .wide, busy: isBusy ? .saving : nil)
			.disabled(code.count != 6)
		Button { (isCodeSent, code, problem) = (false, "", nil) } label: { Text(.uiBack) }.bitteryButton(.quiet, .wide).disabled(isBusy)
	}

	private func said(_ field: Int) -> LocalizedStringResource? { problem?.field == field ? problem?.text : nil }

	private func save() async {
		if isBusy { return }
		let written = newName.trimmingCharacters(in: .whitespaces)
		if written.isEmpty { return problem = (0, .signUpNameTitle) }
		if isNewEmail, !isEmail(address) { return problem = (1, .signInEmailInvalid) }
		if isNewEmail, masterPassword.isEmpty { return problem = (2, .masterPasswordMissing) }
		isBusy = true
		defer { isBusy = false }
		if written != owner, case .failed(let error) = await model.core.request(.changeName(accountId: model.accountId, name: written)) {
			return problem = (0, error.text)
		}
		if !isNewEmail {
			model.messages.say(.saved)
			return dismiss()
		}
		switch await model.core.request(.prepareEmailChange(accountId: model.accountId, currentMasterPassword: masterPassword, newEmail: address)) {
		// Without mail nobody proves the new address, so the person looks at it once more.
		case .succeeded(.emailChangePrepared(let needsCode)): if needsCode { isCodeSent = true } else { isAsking = true }
		case .failed(let error) where error.code == .credentialsRejected: problem = (2, .errorMasterPasswordWrong)
		case .failed(let error): problem = (1, error.said(or: .emailRefused))
		case .succeeded: problem = (1, .emailRefused)
		}
	}

	private func changeEmail(_ code: String?) async {
		isBusy = true
		defer { (isBusy, isAsking) = (false, false) }
		switch await model.change(.email(code: code, newEmail: address), with: masterPassword, refused: code == nil ? .emailRefused : .recoverCodeWrong) {
		case .unknown: problem = (code == nil ? 1 : 3, .emailUnknown(email: address))
		case .wrongPassword: (isCodeSent, problem) = (false, (2, .errorMasterPasswordWrong))
		case .refused(let text): problem = (code == nil ? 1 : 3, text)
		case .locked: break
		case .changed:
			model.messages.say(.emailChanged(email: address))
			if case .success(let sheet) = await model.prepareSheet(.recoveryKey, with: masterPassword) { return self.sheet = sheet }
			model.messages.say(.kitIsDue)
			dismiss()
		}
	}
}
