import SwiftUI

extension UnsavedChange {
	/// The Server has lost it, or only has an older version. Everything of it goes back in one step.
	var isNewerHere: Bool { rejectionCode == "server_is_older" }
}

extension [UnsavedChange] {
	var itemCount: Int { reduce(0) { $0 + $1.items.count } }
}

/// Above the lists: how many there are, why, and one button that brings all of them back.
struct NewerNotice: View {
	let count: Int
	let model: UnsavedModel
	let onShow: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 12) {
			NewerWords(count: count)
			ViewThatFits(in: .horizontal) {
				HStack(spacing: 8) { buttons }
				VStack(spacing: 8) { buttons }
			}
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.quiet)
		.padding(.horizontal, 16)
	}

	@ViewBuilder private var buttons: some View {
		SaveNewer(count: count, model: model) { if model.isLeft { onShow() } }
		Button(action: onShow) { Text(.newerShow) }.bitteryButton()
	}
}

/// The same with what is left to decide. There can be hundreds, so each of them stands here only when somebody asks.
struct NewerItems<Row: View>: View {
	private static var most: Int { 30 }
	let changes: [UnsavedChange]
	let vaults: [VaultProjection]
	let model: UnsavedModel
	let me: String
	let deeds: VaultDeeds
	@ViewBuilder let row: (UnsavedChange) -> Row
	@State private var isOpen = false
	@State private var isChoosing = false
	@State private var isAsking = false
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 12) {
			NewerWords(count: changes.itemCount)
			SaveNewer(count: changes.itemCount, model: model) {}
			if model.isLeft { left }
			Button { isOpen.toggle() } label: { Text(isOpen ? .newerHide : .newerShow) }.bitteryButton()
			if isOpen {
				ForEach(changes.prefix(Self.most), id: \.operationId) { row($0) }
				let more = Array(changes.dropFirst(Self.most)).itemCount
				if more > 0 { Text(more == 1 ? .newerMore : .newerMorePlural(count: "\(more)")).writing(.small).foregroundStyle(look.inkQuiet) }
			}
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.quiet)
		.sheet(isPresented: $isChoosing) {
			let writable = vaults.filter { $0.canWrite && $0.unconfirmedKeyId == nil }
			Chooser(
				title: .vaultChoose, ask: .vaultFind, choices: writable.map { Choice(id: $0.vaultId, label: $0.name, alias: $0.shortForm) }, chosen: nil,
				onChoose: { id in Task { await model.saveNewer(in: id) } }
			) { id in if let vault = writable.first(where: { $0.vaultId == id }) { VaultSign(vault: vault, size: 18) } }
		}
		.sheet(isPresented: $isAsking, onDismiss: { if locked == nil { Task { await model.saveNewer() } } }) {
			if let locked, let keyId = locked.unconfirmedKeyId { KeyTalk(vault: locked, keyId: keyId, me: me, deeds: deeds) }
		}
	}

	/// A Vault with a new key takes nothing before somebody has confirmed it.
	private var locked: VaultProjection? { vaults.first { vault in vault.unconfirmedKeyId != nil && changes.contains { $0.vaultId == vault.vaultId } } }

	@ViewBuilder private var left: some View {
		RowLine()
		if let locked {
			let count = changes.filter { $0.vaultId == locked.vaultId }.itemCount
			Text(count == 1 ? .newerLeftKey(vault: locked.name) : .newerLeftKeyPlural(count: "\(count)", vault: locked.name)).writing(.row)
			Button { isAsking = true } label: { Text(.keyNoticeAsk) }.bitteryButton()
		} else {
			let count = changes.itemCount
			Text(count == 1 ? .newerLeftVault : .newerLeftVaultPlural(count: "\(count)")).writing(.row)
			Button { isChoosing = true } label: { Text(.vaultChoose) }.bitteryButton().disabled(model.isBusy)
		}
	}
}

private struct NewerWords: View {
	let count: Int
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 2) {
			Text(count == 1 ? .newerTitle : .newerTitlePlural(count: "\(count)")).writing(.row.medium)
			Text(.newerText).writing(.small).foregroundStyle(look.inkSoft)
		}
	}
}

private struct SaveNewer: View {
	let count: Int
	let model: UnsavedModel
	let onSaved: () -> Void

	var body: some View {
		Button {
			Task {
				await model.saveNewer()
				onSaved()
			}
		} label: { Text(count == 1 ? .newerSave : .newerSaveAll) }
			.bitteryButton(.main, busy: model.isBusy ? .formSaving : nil)
	}
}
