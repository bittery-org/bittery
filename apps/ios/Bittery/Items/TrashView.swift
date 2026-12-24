import SwiftUI

/// Deleted Items, until somebody brings them back, deletes them for good, or the Server does.
@MainActor @Observable
final class TrashModel {
	/// After this many days the Server deletes what is in the Trash (`server/jobs/sql.rs`).
	private static let keptDays = 90
	private(set) var items: [ListedItem]?
	private(set) var isDeleting = false
	/// One of them, or all.
	var doomed: [ListedItem] = []
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages) {
		(self.core, self.accountId, self.messages) = (core, accountId, messages)
	}

	func watch() async {
		await core.watch(.itemList(accountId: accountId, place: .trash, sorting: nil, utcOffsetMinutes: 0)) {
			if case .itemList(let list)? = $0 { items = list.sections.flatMap(\.items) } else { items = nil }
		}
	}

	func restore(_ item: ListedItem, to vault: String) async {
		switch await core.request(.restoreItem(accountId: accountId, itemId: item.itemId)) {
		case .succeeded: messages.say(.itemRestored(title: item.title, vault: vault))
		case .failed(let error): messages.problem(error.code.text)
		}
	}

	func deleteForGood() async {
		if isDeleting { return }
		isDeleting = true
		defer { isDeleting = false }
		let isAll = doomed.count > 1
		for item in doomed {
			if case .failed(let error) = await core.request(.permanentlyDeleteItem(accountId: accountId, itemId: item.itemId)) {
				return messages.problem(error.code.text)
			}
		}
		doomed = []
		messages.say(isAll ? .trashEmptied : .deletedForGood)
	}

	static func daysLeft(_ deletedAt: String?, now: Date = .now) -> Int {
		let precise = Date.ISO8601FormatStyle(includingFractionalSeconds: true)
		guard let deletedAt, let date = (try? Date(deletedAt, strategy: precise)) ?? (try? Date(deletedAt, strategy: .iso8601))
		else { return keptDays }
		return max(0, Int((Double(keptDays) - now.timeIntervalSince(date) / 86_400).rounded(.up)))
	}
}

struct TrashView: View {
	let vaults: [VaultProjection]
	@State private var model: TrashModel
	@Environment(\.look) private var look

	init(core: any CoreClient, accountId: String, messages: Messages, vaults: [VaultProjection]) {
		self.vaults = vaults
		_model = State(initialValue: TrashModel(core: core, accountId: accountId, messages: messages))
	}

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				HStack {
					Text(.trash).writing(.title).accessibilityAddTraits(.isHeader)
					Spacer()
					if let items = model.items, !items.isEmpty {
						Button { model.doomed = items } label: { Label { Text(.trashEmpty) } icon: { Sign(.lucideTrash2, size: 16) } }
							.bitteryButton()
					}
				}
				.padding(.leading, Sizes.spacingInset)
				.frame(minHeight: 56)
				if let items = model.items {
					if items.isEmpty { EmptyPlace(sign: .lucideTrash2, title: .trashNothing) } else { rows(items) }
				} else {
					LoadingRows()
				}
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.task { await model.watch() }
		.question(isPresented: Binding { !model.doomed.isEmpty } set: { if !$0 { model.doomed = [] } }) {
			let isAll = model.doomed.count > 1
			Question(
				title: isAll ? .trashEmptyTitle : .trashDeleteQuestion(title: model.doomed.first?.title ?? ""),
				text: isAll ? .trashEmptyText(count: "\(model.doomed.count)") : .trashDeleteText, confirm: .deleteForGood, cancel: .cancel,
				isDangerous: true, busy: model.isDeleting ? .trashDeleting : nil, onConfirm: { Task { await model.deleteForGood() } }
			) {}
		}
	}

	private func rows(_ items: [ListedItem]) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(.trashLead).writing(.tiny).foregroundStyle(look.inkQuiet).padding(.horizontal, Sizes.spacingInset).padding(.vertical, 8)
			LazyVStack(spacing: 0) {
				ForEach(Array(items.enumerated()), id: \.element.itemId) { index, item in
					row(item)
						.overlay(alignment: .top) { if index > 0 { RowLine() } }
						.background { Paper(isFirst: index == 0, isLast: index == items.count - 1) }
				}
			}
		}
	}

	private func row(_ item: ListedItem) -> some View {
		let vault = vaults.first { $0.vaultId == item.vaultId }?.name ?? ""
		return HStack(spacing: Sizes.spacingMid) {
			ItemTile(item: item)
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: item.title).writing(.row.medium).lineLimit(1)
				Text(verbatim: vault).writing(.small).foregroundStyle(look.inkSoft).lineLimit(1)
				Text(left(item)).writing(.tiny).foregroundStyle(look.inkQuiet)
			}
			.accessibilityElement(children: .combine)
			Spacer(minLength: 0)
			Button { Task { await model.restore(item, to: vault) } } label: { Text(.restore) }.bitteryButton(.quiet)
				.accessibilityLabel(Text(.trashRestoreNamed(title: item.title)))
			Button { model.doomed = [item] } label: {
				Sign(.lucideTrash2).foregroundStyle(look.inkQuiet).frame(width: 36, height: 44).contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.deleteForGoodNamed(title: item.title)))
		}
		.padding(.horizontal, Sizes.spacingInset)
		.frame(minHeight: 76)
	}

	private func left(_ item: ListedItem) -> LocalizedStringResource {
		switch TrashModel.daysLeft(item.deletedAt) {
		case 0: .trashLeftNone
		case 1: .trashLeftDay
		case let days: .trashLeftDays(count: "\(days)")
		}
	}
}
