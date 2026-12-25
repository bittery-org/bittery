import SwiftUI

/// The Session at the Server is over, and the Account stays open. With the master password everything goes on.
struct SessionEndedQuestion: View {
	@State private var model: UnlockModel
	@Environment(\.dismiss) private var dismiss

	init(core: any CoreClient, account: AccountStatus, root: RootModel) {
		_model = State(initialValue: UnlockModel(
			core: core, accountId: account.accountId, wrong: .sessionEndedErrorRejected, onRefused: root.noteRefusal))
	}

	var body: some View {
		Question(
			title: .sessionEndedDialogTitle, text: .sessionEndedDialogDescription, confirm: .sessionEndedDialogSubmit, cancel: .cancel,
			busy: model.unlock == .working ? .sessionEndedDialogBusy : nil, onConfirm: submit
		) {
			PasswordField(password: $model.masterPassword, onSubmit: submit).disabled(model.isPaused)
			switch model.unlock {
			case .refused(let problem, _): Problem(problem)
			case .paused: Problem(.unlockPause)
			case .asking, .working, .rested: EmptyView()
			}
		}
	}

	private func submit() {
		Task {
			await model.open()
			if model.unlock == .working { dismiss() }
		}
	}
}
