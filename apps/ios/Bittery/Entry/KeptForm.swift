import Foundation

/// A form that somebody was writing in when Bittery locked. Core keeps it sealed and only in memory, and gives it back
/// after the next unlock.
struct KeptForm: Codable, Equatable {
	/// Nothing once Core has all of it, or if nobody has changed it.
	var draft: EntryDraft.Kept?
	/// Which version of the Item the form belongs to. If somebody else has changed it meanwhile, saving asks.
	var asShown: ItemEditGuard?
	var files = Files()

	/// What is still to be done about the files. They are not in here themselves, only their names.
	struct Files: Codable, Equatable {
		/// The names of those that somebody has chosen.
		var missing: [String] = []
		/// The ones that the Item had by then. If another one has come since, it is no longer missing.
		var known: Set<String> = []
		var renamed: [String: String] = [:]
		var removed: Set<String> = []

		var isNothing: Bool { missing.isEmpty && renamed.isEmpty && removed.isEmpty }
	}

	var content: String? { (try? JSONEncoder().encode(self)).flatMap { String(data: $0, encoding: .utf8) } }

	init(draft: EntryDraft.Kept?, asShown: ItemEditGuard?, files: Files) {
		(self.draft, self.asShown, self.files) = (draft, asShown, files)
	}

	init?(content: String) {
		guard let form = try? JSONDecoder().decode(Self.self, from: Data(content.utf8)) else { return nil }
		self = form
	}
}

extension [String] {
	/// Two files can have the same name, so each of the others takes only one along.
	func without(_ others: [String]) -> [String] {
		others.reduce(into: self) { left, name in if let index = left.firstIndex(of: name) { left.remove(at: index) } }
	}
}

extension EntryModel {
	/// The form as it was. An Item that is gone meanwhile becomes a new one, so that nothing is lost.
	static func reopened(core: any CoreClient, accountId: String, messages: Messages, writable: [String]) async -> EntryModel? {
		guard case .succeeded(.draftRead(let kept?)) = await core.request(.readDraft(accountId: accountId)),
			var form = KeptForm(content: kept.content)
		else { return nil }
		if case .item(let itemId) = kept.place, var item = await core.item(itemId, of: accountId), item.deletedAt == nil, writable.contains(item.vaultId) {
			let arrived = item.attachments.filter { !form.files.known.contains($0.attachmentId) }
			form.files.missing = form.files.missing.without(arrived.map(\.name))
			if form.draft != nil || !form.files.isNothing {
				item.editGuard = form.asShown ?? item.editGuard
				return EntryModel(core: core, accountId: accountId, messages: messages, editing: item, kept: form)
			}
		}
		// Nobody has written anything that is not saved, and the files are here or have nowhere to go.
		guard let draft = form.draft else {
			_ = await core.request(.dropDraft(accountId: accountId))
			return nil
		}
		var asNew = form
		// Files and passkeys belong to the Item that is gone.
		asNew.files = KeptForm.Files(missing: form.files.missing)
		if !writable.contains(draft.vaultId) { asNew.draft?.vaultId = writable.first ?? draft.vaultId }
		let blank = EntryDraft(category: draft.category, vaultId: asNew.draft?.vaultId ?? draft.vaultId)
		return EntryModel(core: core, accountId: accountId, messages: messages, draft: blank, kept: asNew)
	}
}

extension CoreClient {
	func item(_ itemId: String, of accountId: String) async -> ItemProjection? {
		do {
			for try await projection in observe(.openItem(accountId: accountId, itemId: itemId)) {
				guard case .openItem(let item)? = projection else { return nil }
				return item.item?.content
			}
		} catch {}
		return nil
	}
}
