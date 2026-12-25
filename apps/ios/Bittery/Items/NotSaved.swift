import SwiftUI

extension UnsavedMark { var reason: LocalizedStringResource { unsavedReason(rejectionCode) } }

/// Why the Server refused it, in one sentence. Never a code or a message of the Server.
func unsavedReason(_ code: String, _ kind: OperationProjectionKind? = nil) -> LocalizedStringResource {
	switch code {
	case "item_version_conflict", "source_vault_mismatch", "attachment_state_conflict", "item_not_trashed": .unsavedReasonChanged
	case "item_trashed": .unsavedReasonTrashed
	case "item_not_found": .unsavedReasonGone
	// Whoever may not rename or delete a Vault can often still open it.
	case "vault_access_denied", "target_vault_access_denied", "team_membership_required":
		kind == .updateVault || kind == .deleteVault ? .unsavedReasonNotManager : .unsavedReasonNoAccess
	case "vault_read_only", "target_vault_read_only": .unsavedReasonReadOnly
	// Not refused: the Server came back from a backup, or a key waits for somebody to confirm it.
	case "server_is_older": .unsavedReasonServerOlder
	case "vault_key_unconfirmed": .unsavedReasonKeyUnconfirmed
	default: .unsavedReasonRefused
	}
}

extension OperationProjectionKind {
	fileprivate var text: LocalizedStringResource {
		switch self {
		case .createVault: .unsavedKindCreateVault
		case .updateVault: .unsavedKindUpdateVault
		case .deleteVault: .unsavedKindDeleteVault
		case .createItem: .unsavedKindCreateItem
		case .updateItem: .unsavedKindUpdateItem
		case .setItemFavorite: .unsavedKindFavorite
		case .trashItem: .unsavedKindTrash
		case .restoreItem: .unsavedKindRestore
		case .moveItem: .unsavedKindMove
		case .permanentlyDeleteItem: .unsavedKindDeleteItem
		case .importItems: .unsavedKindImport
		}
	}
}

/// Decides about a change that the Server refused.
@MainActor @Observable
final class UnsavedModel {
	private(set) var isBusy = false
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages) {
		(self.core, self.accountId, self.messages) = (core, accountId, messages)
	}

	func save(_ operationId: String, in vaultId: String) async {
		await run(.saveUnsavedChange(accountId: accountId, operationId: operationId, vaultId: vaultId)) { messages.say(.unsavedToastSaved) }
	}

	func discard(_ operationId: String) async { await run(.dismissUnsavedChange(accountId: accountId, operationId: operationId)) {} }

	private func run(_ request: RuntimeRequest, _ done: () -> Void) async {
		if isBusy { return }
		isBusy = true
		defer { isBusy = false }
		if case .failed(let error) = await core.request(request) { messages.problem(error.code.text) } else { done() }
	}
}

/// What somebody can do with it.
struct UnsavedActions: View {
	let operationId: String
	/// Whether the person wrote something that exists only here.
	let hasContent: Bool
	let vaults: [VaultProjection]
	let model: UnsavedModel
	@State private var isDiscarding = false

	var body: some View {
		HStack(spacing: 8) {
			if hasContent {
				Menu {
					ForEach(vaults.filter(\.canWrite), id: \.vaultId) { vault in
						Button { Task { await model.save(operationId, in: vault.vaultId) } } label: { Text(verbatim: vault.name) }
					}
				} label: { Text(.unsavedActionSave) }
				.bitteryButton()
			}
			Button { if hasContent { isDiscarding = true } else { discard() } } label: { Text(.unsavedActionDiscard) }
				.bitteryButton(hasContent ? .quietDanger : .normal)
		}
		.disabled(model.isBusy)
		.confirmationDialog(Text(.unsavedDiscardTitle), isPresented: $isDiscarding, titleVisibility: .visible) {
			Button(role: .destructive, action: discard) { Text(.unsavedActionDiscard) }
		} message: { Text(.unsavedDiscardDescription) }
	}

	private func discard() { Task { await model.discard(operationId) } }
}

/// Stands above an Item of which only this Device knows.
struct UnsavedNote: View {
	let mark: UnsavedMark
	let vaults: [VaultProjection]
	let model: UnsavedModel
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 10) {
			(Text(.unsavedStatus).foregroundStyle(look.dangerInk) + Text(verbatim: ". ").foregroundStyle(look.dangerInk) + Text(mark.reason))
				.writing(.row)
			if mark.itemCount > 1 {
				Text(.unsavedImportPart(count: "\(mark.itemCount)")).writing(.small).foregroundStyle(look.inkQuiet)
			}
			UnsavedActions(operationId: mark.operationId, hasContent: true, vaults: vaults, model: model)
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.quiet)
	}
}

/// Says above the lists that the Server refused changes, until the person has decided about them.
struct UnsavedNotice: View {
	let changes: [UnsavedChange]
	let vaults: [VaultProjection]
	let model: UnsavedModel
	let onOpen: (String) -> Void
	@State private var isShown = false
	@Environment(\.look) private var look

	var body: some View {
		if !changes.isEmpty {
			HStack(spacing: 12) {
				Text(changes.count == 1 ? .unsavedNotice : .unsavedNoticePlural(count: "\(changes.count)")).writing(.small)
				Spacer(minLength: 0)
				Button { isShown = true } label: { Text(.unsavedNoticeAction) }.bitteryButton()
			}
			.padding(.leading, 16)
			.padding(.trailing, 8)
			.padding(.vertical, 4)
			.surface(.inner, look.quiet)
			.padding(.horizontal, 16)
			.sheet(isPresented: $isShown) {
				UnsavedList(changes: changes, vaults: vaults, model: model) { itemId in
					isShown = false
					onOpen(itemId)
				}
			}
			.onChange(of: changes.isEmpty) { _, isEmpty in if isEmpty { isShown = false } }
		}
	}
}

private struct UnsavedList: View {
	/// An import can hold hundreds.
	private static let shownNames = 3
	let changes: [UnsavedChange]
	let vaults: [VaultProjection]
	let model: UnsavedModel
	let onOpen: (String) -> Void
	@Environment(\.look) private var look

	var body: some View {
		NavigationStack {
			ScrollView {
				LazyVStack(alignment: .leading, spacing: 10) {
					Text(.unsavedDialogDescription).writing(.row).foregroundStyle(look.inkSoft).padding(.bottom, 6)
					ForEach(changes, id: \.operationId) { change in row(change) }
				}
				.padding(16)
			}
			.navigationTitle(Text(.unsavedDialogTitle))
			.navigationBarTitleDisplayMode(.inline)
		}
		.presentationDetents([.medium, .large])
		.presentationBackground { look.sheet }
		.bitteryLook()
	}

	private func row(_ change: UnsavedChange) -> some View {
		VStack(alignment: .leading, spacing: 6) {
			Text(change.kind.text).writing(.row.medium)
			let names = change.items.compactMap(\.title).prefix(Self.shownNames)
			if change.items.count > Self.shownNames { Text(.unsavedImportCount(count: "\(change.items.count)")).writing(.small) }
			else if !names.isEmpty { Text(verbatim: names.joined(separator: ", ")).writing(.small) }
			if let vault = vaults.first(where: { $0.vaultId == change.vaultId }) {
				Text(verbatim: vault.name).writing(.small).foregroundStyle(look.inkQuiet)
			}
			Text(unsavedReason(change.rejectionCode, change.kind)).writing(.small).foregroundStyle(look.inkQuiet)
			if change.isQuestion, let item = change.items.first {
				Button { onOpen(item.itemId) } label: { Text(.unsavedNoticeAction) }.bitteryButton()
			} else {
				UnsavedActions(operationId: change.operationId, hasContent: change.hasContent, vaults: vaults, model: model)
			}
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.well, look.shadowWell)
	}
}
