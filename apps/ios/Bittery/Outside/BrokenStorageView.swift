import SwiftUI

/// What is known about a reset. Core counts and deletes, this only asks.
@MainActor @Observable
final class ResetModel {
	/// Whose changes would be lost. `nil` until somebody wants to know.
	var losing: [LocalDataAccount]?
	private(set) var isWorking = false
	private(set) var hasFailed = false
	private let core: any CoreClient
	private let onReset: () -> Void

	init(core: any CoreClient, onReset: @escaping () -> Void) {
		(self.core, self.onReset) = (core, onReset)
	}

	func ask() async {
		await work {
			guard case .succeeded(.localData(let accounts)) = await core.request(.inspectLocalData) else { return false }
			losing = accounts.filter { $0.unsentChanges != 0 }
			return true
		}
	}

	func reset() async {
		await work {
			guard case .succeeded = await core.request(.resetLocalData) else { return false }
			losing = nil
			onReset()
			return true
		}
	}

	private func work(_ action: () async -> Bool) async {
		if isWorking { return }
		(isWorking, hasFailed) = (true, false)
		hasFailed = await !action()
		isWorking = false
	}
}

struct BrokenStorageView: View {
	let onRetry: () -> Void
	@State private var model: ResetModel
	@Environment(\.look) private var look

	init(core: any CoreClient, onRetry: @escaping () -> Void) {
		self.onRetry = onRetry
		_model = State(initialValue: ResetModel(core: core, onReset: onRetry))
	}

	var body: some View {
		MessagePage(sign: .lucideTriangleAlert, title: .mobileStorageTitle, text: .mobileStorageText) {
			Button(action: onRetry) {
				Label { Text(.outsideSilentRetry) } icon: { Sign(.lucideRefreshCw, size: 16) }
			}
			.bitteryButton(.main, .wide)
			QuietLink(.localDataResetAction) { Task { await model.ask() } }.disabled(model.isWorking).padding(.top, 4)
			if model.losing == nil, model.hasFailed { Problem(.localDataResetInspectFailed) }
		}
		.question(isPresented: Binding { model.losing != nil } set: { if !$0 { model.losing = nil } }) {
			Question(
				title: .localDataResetTitle, text: .mobileStorageResetText, confirm: .localDataResetAction,
				cancel: .localDataResetCancel, isDangerous: true, busy: model.isWorking ? .localDataResetRunning : nil,
				onConfirm: { Task { await model.reset() } }
			) {
				if let losing = model.losing, !losing.isEmpty { Losses(losing: losing) }
				else { Text(.localDataResetNothingLost).foregroundStyle(look.inkSoft) }
				if model.hasFailed { Problem(.mobileStorageResetFailed) }
			}
		}
	}
}

private struct Losses: View {
	let losing: [LocalDataAccount]
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 12) {
			ForEach(losing, id: \.accountId) { account in
				VStack(alignment: .leading, spacing: 0) {
					Text(verbatim: account.displayIdentity?.email ?? account.accountId).writing(.small.medium)
					Text(lost(account.unsentChanges)).writing(.small).foregroundStyle(look.inkSoft)
				}
			}
		}
		.padding(12)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.well, look.shadowWell)
	}

	private func lost(_ count: Int?) -> LocalizedStringResource {
		switch count {
		case nil: .localDataResetUnsentUnknown
		case 1: .localDataResetUnsent
		case let count?: .localDataResetUnsentPlural(count: "\(count)")
		}
	}
}
