import SwiftUI

/// Asks before a link opens nothing any more.
struct LinkToRevoke: Equatable {
	let accountId: String
	let itemId: String
	let title: String
	let linkId: String
}

extension View {
	func revoking(
		_ link: Binding<LinkToRevoke?>, core: any CoreClient, messages: Messages, onRevoked: @escaping (String) -> Void
	) -> some View {
		question(isPresented: Binding { link.wrappedValue != nil } set: { if !$0 { link.wrappedValue = nil } }) {
			if let link = link.wrappedValue { RevokeQuestion(link: link, core: core, messages: messages, onRevoked: onRevoked) }
		}
	}
}

private struct RevokeQuestion: View {
	let link: LinkToRevoke
	let core: any CoreClient
	let messages: Messages
	let onRevoked: (String) -> Void
	@State private var isRevoking = false
	@State private var problem: LocalizedStringResource?
	@Environment(\.dismiss) private var dismiss

	var body: some View {
		Question(
			title: .shareRevokeTitle(title: link.title), text: .shareRevokeText, confirm: .shareRevoke, cancel: .cancel,
			isDangerous: true, busy: isRevoking ? .shareRevoking : nil, onConfirm: { Task { await revoke() } }
		) { if let problem { Problem(problem) } }
	}

	private func revoke() async {
		(isRevoking, problem) = (true, nil)
		defer { isRevoking = false }
		let outcome = await core.request(.revokeShareLink(accountId: link.accountId, itemId: link.itemId, linkId: link.linkId))
		if case .failed(let error) = outcome { return problem = error.code.text }
		onRevoked(link.linkId)
		messages.say(.shareRevoked)
		dismiss()
	}
}
