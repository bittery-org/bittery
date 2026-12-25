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
		// What stops one of them does not stop the others.
		var problem: RuntimeErrorCode?
		let count = doomed.count
		for item in doomed {
			if case .failed(let error) = await core.request(.permanentlyDeleteItem(accountId: accountId, itemId: item.itemId)) { problem = error.code }
		}
		doomed = []
		if let problem { return messages.problem(problem.text) }
		messages.say(count == 1 ? .deletedForGood : count == items?.count ? .trashEmptied : .trashDeletedMany(count: "\(count)"))
	}

	/// Where somebody only reads, Core deletes nothing for them.
	func deletable(in vaults: [VaultProjection]) -> [ListedItem] {
		let writable = Set(vaults.filter(\.canWrite).map(\.vaultId))
		return (items ?? []).filter { writable.contains($0.vaultId) }
	}

	static func daysLeft(_ deletedAt: String?, now: Date = .now) -> Int {
		guard let date = deletedAt.flatMap(moment) else { return keptDays }
		return max(0, Int((Double(keptDays) - now.timeIntervalSince(date) / 86_400).rounded(.up)))
	}
}

struct TrashView: View {
	let vaults: [VaultProjection]
	@State private var model: TrashModel
	@State private var isAll = false
	@Environment(\.look) private var look

	init(core: any CoreClient, accountId: String, messages: Messages, vaults: [VaultProjection]) {
		self.vaults = vaults
		_model = State(initialValue: TrashModel(core: core, accountId: accountId, messages: messages))
	}

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				if let items = model.items {
					if items.isEmpty { EmptyPlace(sign: .lucideTrash2, title: .trashNothing) } else { rows(items) }
				} else {
					LoadingRows()
				}
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.navigationTitle(Text(.trash))
		.navigationBarTitleDisplayMode(.inline)
		.toolbar {
			ToolbarItem(placement: .topBarTrailing) {
				let items = model.deletable(in: vaults)
				if !items.isEmpty { Button { (model.doomed, isAll) = (items, true) } label: { Text(.trashEmpty) } }
			}
		}
		.task { await model.watch() }
		.question(isPresented: Binding { !model.doomed.isEmpty } set: { if !$0 { model.doomed = [] } }) {
			let (count, kept) = (model.doomed.count, (model.items ?? []).count - model.deletable(in: vaults).count)
			Question(
				title: isAll ? .trashEmptyTitle : .trashDeleteQuestion(title: model.doomed.first?.title ?? ""),
				text: isAll && count > 1 ? .trashEmptyText(count: "\(count)") : .trashDeleteText, confirm: .deleteForGood, cancel: .cancel,
				isDangerous: true, busy: model.isDeleting ? .trashDeleting : nil, onConfirm: { Task { await model.deleteForGood() } }
			) {
				if isAll, kept > 0 { Text(kept == 1 ? .trashKeptOne : .trashKept(count: "\(kept)")).writing(.row).foregroundStyle(look.inkSoft) }
			}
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
		let place = vaults.first { $0.vaultId == item.vaultId }
		let vault = place?.name ?? ""
		return HStack(alignment: .top, spacing: Sizes.spacingMid) {
			ItemTile(item: item)
			VStack(alignment: .leading, spacing: 0) {
				VStack(alignment: .leading, spacing: 0) {
					Text(verbatim: item.title).writing(.row.medium).lineLimit(2)
					Text(verbatim: vault).writing(.small).foregroundStyle(look.inkSoft).lineLimit(1)
				}
				.accessibilityElement(children: .combine)
				// Below the name, which needs the whole line.
				HStack(spacing: 4) {
					Text(left(item)).writing(.tiny).foregroundStyle(look.inkQuiet)
					Spacer(minLength: 8)
					if place?.canWrite == true { ways(item, vault) }
				}
				.frame(minHeight: place?.canWrite == true ? 44 : 0)
			}
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.top, 10)
		.padding(.bottom, place?.canWrite == true ? 2 : 10)
	}

	@ViewBuilder private func ways(_ item: ListedItem, _ vault: String) -> some View {
		Button { Task { await model.restore(item, to: vault) } } label: { Text(.restore).fixedSize() }.bitteryButton(.quiet)
			.accessibilityLabel(Text(.trashRestoreNamed(title: "\(item.title), \(vault)")))
		Button { (model.doomed, isAll) = ([item], false) } label: {
			Sign(.lucideTrash2).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		.padding(.trailing, -10)
		.accessibilityLabel(Text(.deleteForGoodNamed(title: "\(item.title), \(vault)")))
	}

	private func left(_ item: ListedItem) -> LocalizedStringResource {
		switch TrashModel.daysLeft(item.deletedAt) {
		case 0: .trashLeftNone
		case 1: .trashLeftDay
		case let days: .trashLeftDays(count: "\(days)")
		}
	}
}
