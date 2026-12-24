import SwiftUI

/// The others who have an Account on this Device, and the way to one more. It belongs into a menu.
struct OtherAccounts: View {
	let model: RootModel

	var body: some View {
		Section {
			ForEach(model.others, id: \.accountId) { account in
				Button { model.show(account.accountId) } label: {
					Text(verbatim: account.displayName)
					Text(verbatim: model.label(of: account))
					if account.access != .unlocked { Image(.lucideLock).accessibilityLabel(Text(.accountIsLocked)) }
				}
			}
			Button { model.addAccount() } label: { Label { Text(.accountAdd) } icon: { Image(.lucidePlus) } }
		} header: {
			if !model.others.isEmpty { Text(.accountsOther) }
		}
	}
}

/// The person: what belongs to them, and the way out.
struct PersonMenu: View {
	let account: AccountStatus
	let model: RootModel
	let onSettings: () -> Void
	let onTrash: () -> Void
	let onLogOut: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		Menu {
			Section {
				OtherAccounts(model: model)
			} header: {
				Text(verbatim: "\(account.displayName)\n\(model.label(of: account))")
			}
			Section {
				Button(action: onSettings) { Label { Text(.settings) } icon: { Image(.lucideSettings) } }
				Button(action: onTrash) { Label { Text(.trash) } icon: { Image(.lucideTrash2) } }
			}
			Section {
				Button { Task { await model.lock() } } label: { Label { Text(.lock) } icon: { Image(.lucideLock) } }
				Button(role: .destructive, action: onLogOut) { Label { Text(.navMenuLogOut) } icon: { Image(.lucideLogOut) } }
			}
		} label: {
			Avatar(
				name: account.displayName, size: 44, writing: .small.with { $0.weight = 600 }, ground: look.lift,
				layers: look.shadowFloat)
		}
		.buttonStyle(PressedStyle())
		.accessibilityLabel(Text(.navAccount(name: account.displayName)))
	}
}
