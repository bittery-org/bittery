import SwiftUI

/// Logging out removes the Account from this Device. What is left of it is said, and can be tried again.
@MainActor @Observable
final class LogOutModel {
	private(set) var isWorking = false
	/// What could not be deleted. Empty when Core refused, because nobody knows then.
	private(set) var leftovers: [TeardownPhase]?
	private let core: any CoreClient
	private let accountId: String

	init(core: any CoreClient, accountId: String) {
		(self.core, self.accountId) = (core, accountId)
	}

	/// Answers whether nothing of it is left.
	func remove() async -> Bool {
		if isWorking { return false }
		isWorking = true
		defer { isWorking = false }
		guard case .succeeded(.teardown(let failures, _, let status)) = await core.request(.removeAccount(accountId: accountId))
		else {
			leftovers = []
			return false
		}
		leftovers = status == .complete ? nil : failures
		return status == .complete
	}
}

struct LogOutQuestion: View {
	@State private var model: LogOutModel
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(core: any CoreClient, accountId: String) {
		_model = State(initialValue: LogOutModel(core: core, accountId: accountId))
	}

	var body: some View {
		let left = model.leftovers
		Question(
			title: left == nil ? .navLogOutConfirmTitle : .navLogOutIncompleteTitle,
			text: left.map { $0.isEmpty ? .navLogOutIncompleteRefused : .navLogOutIncompleteDescription }
				?? .navLogOutConfirmDescription,
			confirm: left == nil ? .navLogOutConfirmAction : .navLogOutIncompleteRetry,
			cancel: left == nil ? .navLogOutConfirmCancel : .navLogOutIncompleteClose,
			isDangerous: true,
			busy: model.isWorking ? .navLogOutBusy : nil,
			onConfirm: { Task { if await model.remove() { dismiss() } } }
		) {
			ForEach(left ?? [], id: \.self) { area in
				Text(area == .replica ? .teardownAreaReplica : .teardownAreaPlatformStorage)
					.writing(.row)
					.foregroundStyle(look.inkSoft)
			}
		}
	}
}
