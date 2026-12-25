import Foundation

/// A form that somebody was writing in when Bittery locked. Core keeps it sealed and only in memory, and gives it back
/// after the next unlock.
struct KeptForm: Codable, Equatable {
	var draft: EntryDraft.Kept
	/// Which version of the Item the form belongs to. If somebody else has changed it meanwhile, saving asks.
	var asShown: ItemEditGuard?
	/// Files were chosen, renamed or taken out, and that is not in here.
	var lacksFiles: Bool

	var content: String? { (try? JSONEncoder().encode(self)).flatMap { String(data: $0, encoding: .utf8) } }

	init(draft: EntryDraft.Kept, asShown: ItemEditGuard?, lacksFiles: Bool) {
		(self.draft, self.asShown, self.lacksFiles) = (draft, asShown, lacksFiles)
	}

	init?(content: String) {
		guard let form = try? JSONDecoder().decode(Self.self, from: Data(content.utf8)) else { return nil }
		self = form
	}
}

extension EntryModel {
	/// The form as it was. An Item that is gone meanwhile becomes a new one, so that nothing is lost.
	static func reopened(core: any CoreClient, accountId: String, messages: Messages, writable: [String]) async -> EntryModel? {
		guard case .succeeded(.draftRead(let kept?)) = await core.request(.readDraft(accountId: accountId)),
			let form = KeptForm(content: kept.content)
		else { return nil }
		if case .item(let itemId) = kept.place, var item = await core.item(itemId, of: accountId), item.deletedAt == nil, writable.contains(item.vaultId) {
			item.editGuard = form.asShown ?? item.editGuard
			return EntryModel(core: core, accountId: accountId, messages: messages, editing: item, kept: form)
		}
		var asNew = form
		// Files and passkeys belong to the Item that is gone.
		if !writable.contains(form.draft.vaultId) { asNew.draft.vaultId = writable.first ?? form.draft.vaultId }
		let blank = EntryDraft(category: asNew.draft.category, vaultId: asNew.draft.vaultId)
		return EntryModel(core: core, accountId: accountId, messages: messages, draft: blank, kept: asNew)
	}
}

extension CoreClient {
	fileprivate func item(_ itemId: String, of accountId: String) async -> ItemProjection? {
		do {
			for try await projection in observe(.openItem(accountId: accountId, itemId: itemId)) {
				guard case .openItem(let item)? = projection else { return nil }
				return item.item?.content
			}
		} catch {}
		return nil
	}
}
