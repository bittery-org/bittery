import SwiftUI

struct PasswordSheet: View {
	private static let shortest = 8
	let model: AccountModel
	let owner: String
	let isTravelling: Bool
	@State private var current = ""
	@State private var next = ""
	@State private var again = ""
	@State private var problem: (field: Int, text: LocalizedStringResource)?
	@State private var isBusy = false
	@State private var sheet: NewSheet?
	@Environment(\.dismiss) private var dismiss

	var body: some View {
		if let sheet {
			AccountSheet(title: .kitTitleNew, isHeld: true) { NewKit(model: model, owner: owner, sheet: sheet) { dismiss() } }
		} else {
			AccountSheet(title: .masterPassword, isBusy: isBusy) {
				if isTravelling { JourneyFirst() } else {
					field(0, .passwordCurrent, $current)
					field(1, .passwordNew, $next, hint: .passwordNewHint)
					field(2, .passwordAgain, $again).onSubmit { Task { await save() } }
					Paragraph(.settingKitEnds)
					Button { Task { await save() } } label: { Text(.passwordChange) }.bitteryButton(.main, .wide, busy: isBusy ? .passwordBusy : nil)
				}
			}
		}
	}

	private func field(_ index: Int, _ label: LocalizedStringResource, _ text: Binding<String>, hint: LocalizedStringResource? = nil) -> some View {
		Field(label: label, text: text, hint: hint, error: problem?.field == index ? problem?.text : nil, isSecret: true)
			.onChange(of: text.wrappedValue) { problem = nil }
	}

	private func save() async {
		if isBusy { return }
		if current.isEmpty { return problem = (0, .passwordCurrentMissing) }
		if next.count < Self.shortest { return problem = (1, .passwordNewTooShort) }
		if next != again { return problem = (2, .passwordNotTheSame) }
		isBusy = true
		defer { isBusy = false }
		switch await model.change(.masterPassword(newMasterPassword: next), with: current, refused: .passwordRefused) {
		case .wrongPassword: problem = (0, .errorMasterPasswordWrong)
		case .refused(let text): problem = (1, text)
		case .unknown: problem = (1, .passwordUnknown)
		case .locked: break
		case .changed:
			model.messages.say(.passwordChanged)
			if case .success(let sheet) = await model.prepareSheet(.recoveryKey, with: next) { return self.sheet = sheet }
			model.messages.say(.kitIsDue)
			dismiss()
		}
	}
}
