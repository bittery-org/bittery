import SwiftUI

/// What somebody writes about one Item, new or not. Core checks it once it is saved.
@MainActor @Observable
final class EntryModel {
	private(set) var draft: EntryDraft
	/// The line that cannot be saved like this.
	private(set) var wrong: TextName?
	private(set) var isSaving = false
	/// The addresses that somebody signs in with most.
	private(set) var usernames: [String] = []
	/// The line that somebody has just added or brought back. It takes the focus.
	private(set) var fresh: String?
	private var start: EntryDraft
	/// What somebody has written themselves. Bittery does not change it any more.
	private var own: Set<TextName> = []
	/// The answer to the last letters counts, and no older one.
	private var asked = 0
	private let edits: ItemProjection?
	let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages, draft: EntryDraft) {
		(self.core, self.accountId, self.messages, self.draft, start, edits) = (core, accountId, messages, draft, draft, nil)
	}

	init(core: any CoreClient, accountId: String, messages: Messages, editing item: ItemProjection) {
		let draft = EntryDraft(item)
		(self.core, self.accountId, self.messages, self.draft, start, edits) = (core, accountId, messages, draft, draft, item)
	}

	var isNew: Bool { edits == nil }

	/// What the Item was called when the form opened.
	var startTitle: String { start[.title] }

	/// Whether somebody would lose something.
	var isChanged: Bool { draft.written != start.written || draft.vaultId != start.vaultId }

	var canSave: Bool { !isNew || !draft[.title].isEmpty || !draft[.cardNumber].isEmpty }

	func change(_ change: (inout EntryDraft) -> Void) { change(&draft) }

	func write(_ name: TextName, _ text: String) {
		if text == draft[name] { return }
		draft[name] = text
		if wrong == name { wrong = nil }
		if text.isEmpty { own.remove(name) } else { own.insert(name) }
		if name == .codeKey, text.lowercased().hasPrefix("otpauth:") { return readLink(text) }
		if isNew, let line = line(for: name) { suggest(line) }
	}

	/// Once somebody goes on: a website written as the name is both.
	func finishName() async {
		guard isNew, draft.category == .login, case let written = draft[.title], !written.isEmpty else { return }
		guard let found = await suggestions(.loginTitle(text: written)), let title = found.title, draft[.title] == written else { return }
		draft[.title] = title
		if !own.contains(.website), let website = found.website { draft[.website] = website }
	}

	func open() async {
		if isNew, let found = await suggestions(nil) { usernames = found.usernames }
	}

	func startOver(as category: ItemCategory, holder: String) {
		draft = draft.changed(to: category)
		start = EntryDraft(category: category, vaultId: draft.vaultId)
		if category == .creditCard { (draft[.holder], start[.holder]) = (holder, holder) }
		(wrong, own) = (nil, draft[.title].isEmpty ? [] : [.title])
	}

	func add(_ line: OptionalLine) {
		draft.lines.insert(line)
		if case .text(let name) = line { fresh = name.rawValue }
	}

	/// Something with content only goes when the form is saved. An empty line is gone at once.
	func remove(_ line: OptionalLine) {
		switch line {
		case .codeKind:
			draft.code = CodeKind()
			draft.lines.remove(line)
		case .tags:
			draft.tags = []
			draft.lines.remove(line)
		case .text(let name):
			let isStored = name == .codeKey && draft.hasStoredKey
			if draft[name].isEmpty, !isStored { draft.lines.remove(line) } else { draft.removed.insert(name.rawValue) }
		}
	}

	func add<Entry: Identifiable>(_ entry: Entry, to list: WritableKeyPath<EntryDraft, [Entry]>) where Entry.ID == String {
		draft[keyPath: list].append(entry)
		fresh = entry.id
	}

	func remove<Entry: Identifiable>(
		_ entry: Entry, from list: WritableKeyPath<EntryDraft, [Entry]>, isEmpty: Bool
	) where Entry.ID == String {
		if isEmpty { draft[keyPath: list].removeAll { $0.id == entry.id } } else { draft.removed.insert(entry.id) }
	}

	func bringBack(_ id: String) {
		draft.removed.remove(id)
		fresh = id
	}

	/// Answers the Item once Core has it. The form stays open if a line is wrong or something fails.
	func save() async -> String? {
		if isSaving { return nil }
		isSaving = true
		defer { isSaving = false }
		await finishName()
		let request: RuntimeRequest
		if let edits, let asShown = edits.editGuard {
			if draft.written == start.written { return await moved(edits.itemId) }
			request = .updateItem(accountId: accountId, draft: draft.written, guard: asShown, itemId: edits.itemId)
		} else {
			request = .createItem(accountId: accountId, draft: draft.written, vaultId: draft.vaultId)
		}
		switch await core.request(request) {
		case .succeeded(.accepted(let itemId, _, _)):
			if !isNew { return await moved(itemId) }
			messages.say(.itemSaved(title: draft[.title]))
			return itemId
		case .succeeded(.itemDraftRefused(let field)): wrong = field.name
		case .succeeded(.itemEditNotSaved):
			// Nothing is lost: it waits as a change that was not saved.
			messages.problem(.unsavedStatus)
			return edits?.itemId
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		case .failed(let error): messages.problem(error.code.text)
		}
		return nil
	}

	/// Another Vault is a change of its own, after everything else.
	private func moved(_ itemId: String) async -> String? {
		if draft.vaultId != start.vaultId {
			let request = RuntimeRequest.moveItem(accountId: accountId, itemId: itemId, targetVaultId: draft.vaultId)
			if case .failed(let error) = await core.request(request) {
				// What was written is saved by now, and only the Vault is still the old one.
				messages.problem(error.code.text)
				return itemId
			}
		}
		messages.say(.itemChangesSaved)
		return itemId
	}

	private func line(for name: TextName) -> WrittenLine? {
		switch (draft.category, name) {
		case (.login, .title): .loginTitle(text: draft[.title])
		case (.login, .website): .website(text: draft[.website])
		case (.creditCard, .cardNumber): .cardNumber(text: draft[.cardNumber])
		case (.identity, .title): .identityTitle(text: draft[.title])
		case (.identity, .firstName), (.identity, .lastName):
			.personName(firstName: draft[.firstName], lastName: draft[.lastName])
		default: nil
		}
	}

	private func suggest(_ line: WrittenLine) {
		asked += 1
		let mine = asked
		Task {
			guard let found = await suggestions(line), mine == asked else { return }
			// A title that is a website only changes once somebody has left the line.
			if case .loginTitle = line {} else { guess(.title, found.title) }
			if case .loginTitle = line, found.title != nil {} else { guess(.website, found.website) }
			guess(.firstName, found.firstName)
			guess(.lastName, found.lastName)
		}
	}

	private func guess(_ name: TextName, _ text: String?) {
		if let text, !own.contains(name) { draft[name] = text }
	}

	private func suggestions(_ line: WrittenLine?) async -> ItemSuggestions? {
		let request = RuntimeRequest.suggestItemValues(accountId: accountId, vaultId: draft.vaultId, written: line)
		guard case .succeeded(.itemValuesSuggested(let suggestions)) = await core.request(request) else { return nil }
		return suggestions
	}

	private func readLink(_ link: String) {
		Task {
			guard case .succeeded(.totpLinkRead(let setup?)) = await core.request(.readTotpLink(link: link)),
				draft[.codeKey] == link
			else { return }
			draft.take(setup)
		}
	}
}

extension ItemDraftField {
	fileprivate var name: TextName {
		switch self {
		case .title: .title
		case .cardNumber: .cardNumber
		case .expiryDate: .expiryDate
		case .dateOfBirth: .dateOfBirth
		case .totpSecret: .codeKey
		}
	}
}
