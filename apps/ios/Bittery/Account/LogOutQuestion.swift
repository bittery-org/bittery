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
	/// Changes that only this Device has: not sent yet, or refused and not decided about.
	private let lost: Int
	@State private var model: LogOutModel
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(core: any CoreClient, account: AccountStatus) {
		lost = account.unsentChanges + account.unsavedChanges
		_model = State(initialValue: LogOutModel(core: core, accountId: account.accountId))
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
			if left == nil, lost > 0 {
				Text(lost == 1 ? .signOutLosesOne : .signOutLoses(count: "\(lost)")).writing(.row.medium).foregroundStyle(look.dangerInk)
			}
			ForEach(left ?? [], id: \.self) { area in
				Text(area == .replica ? .teardownAreaReplica : .teardownAreaPlatformStorage)
					.writing(.row)
					.foregroundStyle(look.inkSoft)
			}
		}
	}
}
