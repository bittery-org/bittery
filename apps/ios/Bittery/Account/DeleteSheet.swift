import SwiftUI

/// Core deletes the Account at the Server and then on this Device.
struct DeleteSheet: View {
	let model: AccountModel
	let vaults: [VaultProjection]
	let email: String
	/// The page is gone by then, so somebody else says it.
	let onDeleted: () -> Void
	@State private var count = 0
	@State private var masterPassword = ""
	@State private var problem: LocalizedStringResource?
	@State private var isBusy = false
	@Environment(\.look) private var look

	private var mine: [VaultProjection] { vaults.filter { $0.peopleCount <= 1 } }

	var body: some View {
		AccountSheet(title: .accountDelete, isBusy: isBusy) {
			Text(.accountDeleteAll).writing(.row.medium)
			if count > 0 {
				let names = mine.map(\.name)
				let words = names.count > 3 ? Array(names.prefix(2)) + [String(localized: .vaultsMoreCount(count: "\(names.count - 2)"))] : names
				let which = words.formatted(.list(type: .and))
				Paragraph(count == 1 ? .accountDeleteItemsOne(vaults: which) : .accountDeleteItems(count: "\(count)", vaults: which))
			}
			if mine.count < vaults.count { Paragraph(.accountDeleteShared) }
			Paragraph(.accountDeleteFinal)
			Field(label: .masterPassword, text: $masterPassword, error: problem, isSecret: true).onChange(of: masterPassword) { problem = nil }
			Button { Task { await delete() } } label: { Text(.accountDelete) }.bitteryButton(.danger, .wide, busy: isBusy ? .accountDeleteBusy : nil)
		}
		.task { count = await model.countItems(in: mine) ?? 0 }
	}

	private func delete() async {
		if isBusy { return }
		if masterPassword.isEmpty { return problem = .masterPasswordMissing }
		isBusy = true
		defer { isBusy = false }
		switch await model.core.request(.deleteAccount(accountId: model.accountId, confirmEmail: email, masterPassword: masterPassword)) {
		case .succeeded(.accountDeletion(.deleted)): onDeleted()
		case .succeeded(.accountDeletion(.blocked)): problem = .accountDeleteBlocked
		case .succeeded(.accountDeletion(.confirmationEmailMismatch)): problem = .accountDeleteOtherEmail
		case .succeeded: problem = .accountNotDeleted
		case .failed(let error) where error.code.mayHaveCounted: problem = .accountDeleteUnknown
		case .failed(let error): problem = error.said(or: .accountNotDeleted)
		}
	}
}
