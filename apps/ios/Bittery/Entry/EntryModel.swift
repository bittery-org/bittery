import SwiftUI

/// What somebody writes about one Item, new or not. Core checks it once it is saved.
@MainActor @Observable
final class EntryModel {
	private(set) var draft: EntryDraft
	/// The line that cannot be saved like this.
	private(set) var wrong: TextName?
	private(set) var isSaving = false
	/// The Item is saved, and these files of it are not.
	private(set) var left: FilesLeft?
	/// The addresses that somebody signs in with most.
	private(set) var usernames: [String] = []
	/// How many Items in this Vault have the name of the new one already.
	private(set) var twins = 0
	/// The line that somebody has just added or brought back. It takes the focus.
	private(set) var fresh: String?
	private var start: EntryDraft
	/// The last password that Bittery made for this form.
	private var made: String?
	/// What somebody has written themselves. Bittery does not change it any more.
	private var own: Set<TextName> = []
	/// The answer to the last letters counts, and no older one.
	private var asked = 0
	private let edits: ItemProjection?
	let core: any CoreClient
	private let accountId: String
	private let messages: Messages

	/// Somebody had chosen these before the Lock, and only they can do it again.
	private var lost: [String] = []
	/// The ones of them that they have not chosen again.
	var missing: [String] { lost.without(newNames) }
	private var newNames: [String] { draft.files.filter { $0.chosen != nil }.map(\.shownName) }
	/// What Core has of this form.
	private var kept: KeptForm?
	private var isClosed = false
	/// Core has all that somebody wrote, so nothing of it is a draft any more. Files may still be on their way.
	private var isTaken = false
	/// They have arrived as well, or never will.
	private var isDone = false
	/// What a new one has become.
	private var savedId: String?
	/// What Core is asked about the draft, one after the other.
	private var turn: Task<Void, Never>?
	/// The Server has refused all of it. What somebody wrote waits among the changes that were not saved.
	private(set) var isRefused = false

	init(core: any CoreClient, accountId: String, messages: Messages, draft: EntryDraft, kept: KeptForm? = nil) {
		(self.core, self.accountId, self.messages, self.draft, start, edits) = (core, accountId, messages, draft, draft, nil)
		bringBack(kept)
	}

	init(core: any CoreClient, accountId: String, messages: Messages, editing item: ItemProjection, kept: KeptForm? = nil) {
		let draft = EntryDraft(item)
		(self.core, self.accountId, self.messages, self.draft, start, edits) = (core, accountId, messages, draft, draft, item)
		bringBack(kept)
	}

	private func bringBack(_ form: KeptForm?) {
		guard let form else { return }
		if let written = form.draft { draft.bringBack(written) }
		for index in draft.files.indices { if let name = form.files.renamed[draft.files[index].id] { draft.files[index].name = name } }
		draft.removed.formUnion(form.files.removed)
		(kept, lost) = (form, form.files.missing)
		own = Set(TextName.allCases.filter { !draft[$0].isEmpty })
	}

	/// What was on its way when Bittery locked can have arrived all the same, and this phone hears of it a moment later.
	func followArrivals() async {
		guard let edits, !lost.isEmpty else { return }
		do {
			for try await projection in core.observe(.openItem(accountId: accountId, itemId: edits.itemId)) {
				guard case .openItem(let open)? = projection, let now = open.item?.content.attachments, !isSaving else { continue }
				let arrived = now.filter { file in !start.files.contains { $0.id == file.attachmentId } }
				lost = lost.without(arrived.map(\.name))
				let files = arrived.map { EntryFile(id: $0.attachmentId, name: $0.name, size: $0.fileSize) }
				draft.files += files
				start.files += files
			}
		} catch {}
	}

	/// A Lock can come at any time, and then this is what is left of the form. Also while it is being saved: a Lock ends a
	/// file on its way, and the text comes after it. When this ends, nothing is under way any more that concerns the draft.
	func keep() async {
		var isWritten = false
		await inTurn { [self] in isWritten = await keepNow() }
		// The keyboard has a window of its own, and nobody sees a touch there.
		if isWritten, isChanged, !isSaving { _ = await core.request(.recordActivity(accountId: accountId)) }
	}

	/// Answers whether somebody has written something since the last time.
	private func keepNow() async -> Bool {
		if isClosed { return false }
		guard let form = toKeep else {
			await dropNow()
			return false
		}
		guard form != kept, let content = form.content else { return false }
		let place: DraftPlace = (savedId ?? edits?.itemId).map { .item(itemId: $0) } ?? .new(category: draft.category)
		let request = RuntimeRequest.keepDraft(accountId: accountId, content: content, place: place, vaultId: draft.vaultId)
		if case .succeeded = await core.request(request) { kept = form }
		return true
	}

	private var toKeep: KeptForm? {
		if isDone { return nil }
		let isWritten = !isTaken && (isRewritten || draft.vaultId != start.vaultId || hidesSomething || isNew && areFilesChanged)
		let stored = draft.files.filter { $0.chosen == nil }
		let files = KeptForm.Files(
			missing: missing + newNames, known: Set(start.files.map(\.id)),
			renamed: Dictionary(uniqueKeysWithValues: stored.filter { file in start.files.first { $0.id == file.id }?.name != file.name }.map { ($0.id, $0.name) }),
			removed: draft.removed.intersection(stored.map(\.id)))
		if !isWritten, files.isNothing { return nil }
		return KeptForm(draft: isWritten ? draft.kept : nil, asShown: isWritten ? edits?.editGuard : nil, files: files)
	}

	/// Nothing of the form is on its way any more.
	private func finish() async {
		isDone = true
		await drop()
	}

	func close() async {
		isClosed = true
		await drop()
	}

	/// Nothing of it is worth keeping any more.
	private func drop() async { await inTurn { [self] in await dropNow() } }

	private func dropNow() async {
		if kept == nil { return }
		if case .succeeded = await core.request(.dropDraft(accountId: accountId)) { kept = nil }
	}

	/// Gives Core all that somebody wrote. Nobody keeps a draft meanwhile, or it would come back although it is saved.
	private func hand(_ request: RuntimeRequest) async -> RuntimeOutcome {
		var outcome = RuntimeOutcome.failed(RuntimeError(code: .cancelled, message: ""))
		await inTurn { [self] in
			outcome = await core.request(request)
			switch outcome {
			case .succeeded(.accepted(let itemId, _, _)):
				isTaken = true
				if isNew { savedId = itemId }
			case .succeeded(.itemEditNotSaved): isDone = true
			default: return
			}
			// Core has let go of the one for the text by itself.
			_ = await keepNow()
		}
		return outcome
	}

	/// A task of its own, because the page may go while Core is busy. What it keeps then still has to be dropped.
	private func inTurn(_ work: @escaping @MainActor () async -> Void) async {
		let before = turn
		let mine = Task {
			await before?.value
			await work()
		}
		turn = mine
		await mine.value
	}

	var isNew: Bool { edits == nil }

	/// What the Item was called when the form opened.
	var startTitle: String { start[.title] }

	/// Whether somebody would lose something.
	var isChanged: Bool {
		left == nil && (isRewritten || draft.vaultId != start.vaultId || areFilesChanged || hidesSomething)
	}

	/// Whether Core has something to change in the Item itself.
	private var isRewritten: Bool { draft.written != start.written || !draft.removedPasskeys.isEmpty }

	/// Somebody wrote something for another kind of Item, and this one has no line for it.
	var hidesSomething: Bool {
		own.contains { !draft.shows($0) && !draft[$0].isEmpty }
			|| draft.category != .login && draft.websites.contains { !$0.url.isEmpty }
			|| draft.category != .identity && (draft.phones != start.phones || draft.addresses != start.addresses)
	}

	private var areFilesChanged: Bool { draft.files != start.files || draft.files.contains { draft.removed.contains($0.id) } }

	var canSave: Bool { !isNew || !draft[.title].isEmpty || !draft[.cardNumber].isEmpty }

	/// Whatever somebody changes while the form is on its way would be gone when it closes.
	func change(_ change: (inout EntryDraft) -> Void) { if !isSaving { change(&draft) } }

	func write(_ name: TextName, _ text: String) {
		if text == draft[name] || isSaving { return }
		draft[name] = text
		if wrong == name { wrong = nil }
		if text.isEmpty { own.remove(name) } else { own.insert(name) }
		if name == .codeKey, text.lowercased().hasPrefix("otpauth:") { return readLink(text) }
		if isNew, let line = line(for: name) { suggest(line) }
	}

	func use(made password: String) {
		made = password
		write(.password, password)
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

	func countTwins() async {
		if !isNew { return }
		let request = RuntimeRequest.countTwins(accountId: accountId, category: draft.category, title: draft[.title], vaultId: draft.vaultId)
		let answer = await core.request(request)
		if Task.isCancelled { return }
		if case .succeeded(.twinsCounted(let count)) = answer { twins = count } else { twins = 0 }
	}

	/// How strong a password is that somebody typed. Nothing for the one that was there already.
	func rating() async -> NewPasswordStrength? {
		let password = draft[.password]
		if password.isEmpty || password == start[.password] { return nil }
		guard case .succeeded(.passwordRated(let strength)) = await core.request(.ratePassword(password: password)) else { return nil }
		return strength
	}

	func startOver(as category: ItemCategory, holder: String) {
		let blank = EntryDraft(category: category, vaultId: draft.vaultId)
		draft.change(to: blank)
		start.change(to: blank)
		if category == .creditCard, !own.contains(.holder) { (draft[.holder], start[.holder]) = (holder, holder) }
		if !draft[.title].isEmpty { own.insert(.title) }
		wrong = nil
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

	func remove(_ passkey: PublicPasskey) { draft.removed.insert(passkey.credentialId) }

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
			// Files need the Server and the rest does not, and Core changes no file while an edit of the Item
			// waits to be sent. So they go first, and the form knows what is done already. A file that is gone does not come
			// back when Core refuses the rest, so that is asked before.
			//
			// An Item that goes to another Vault goes there first, together with what somebody wrote, and its files follow. So
			// nobody in the Vault that it leaves gets to see any of it.
			let isMoving = draft.vaultId != start.vaultId
			if !isMoving, areFilesChanged, draft.written != start.written {
				switch await core.request(.checkItemDraft(accountId: accountId, draft: draft.written, guard: asShown)) {
				case .succeeded(.itemDraftRefused(let field)):
					wrong = field.name
					return nil
				case .failed(let error):
					messages.problem(error.text)
					return nil
				case .succeeded: break
				}
			}
			if !isMoving, let problem = await changeFiles(of: edits.itemId, in: nil) {
				messages.problem(problem.text)
				return nil
			}
			if isRewritten {
				request = .updateItem(
					accountId: accountId, draft: draft.written, guard: asShown, itemId: edits.itemId, removedPasskeys: draft.removedPasskeys,
					targetVaultId: isMoving ? draft.vaultId : nil)
			} else if isMoving {
				request = .moveItem(accountId: accountId, itemId: edits.itemId, targetVaultId: draft.vaultId)
			} else {
				await finish()
				messages.say(.itemChangesSaved)
				return edits.itemId
			}
		} else {
			request = .createItem(accountId: accountId, draft: draft.written, vaultId: draft.vaultId)
		}
		switch await hand(request) {
		case .succeeded(.accepted(let itemId, _, _)):
			await noteMade()
			if !isNew { return await finishFiles(of: itemId) }
			return await send(draft.files, of: itemId)
		case .succeeded(.itemDraftRefused(let field)): wrong = field.name
		case .succeeded(.itemEditNotSaved):
			// Nothing is lost: it waits as a change that was not saved.
			messages.problem(.unsavedStatus)
			return edits?.itemId
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		case .failed(let error): messages.problem(error.text)
		}
		return nil
	}

	/// The last ones that Bittery made. Somebody may have set one on a website and saved nothing.
	func madeLately() async -> [MadePassword] {
		guard case .succeeded(.madePasswords(let passwords)) = await core.request(.readMadePasswords(accountId: accountId)) else { return [] }
		return Array(passwords.prefix(3))
	}

	/// Whoever takes along or saves a password that Bittery made finds it among those that were made lately.
	func noteMade(isTakenAlong: Bool = false) async {
		let password = draft[.password]
		guard draft.category == .login, password == made, password != start[.password] else { return }
		_ = await core.request(.noteMadePassword(accountId: accountId, address: draft[.website], password: password, waitsFor: isTakenAlong ? edits?.itemId : nil))
	}

	/// The Item is in its new Vault. What is left of its files goes there, and to no other.
	private func finishFiles(of itemId: String) async -> String? {
		if let problem = await changeFiles(of: itemId, in: draft.vaultId) {
			if await isRefused(itemId, problem.code) { return nil }
			let files = draft.files.filter { isChanged($0) }
			left = FilesLeft(itemId: itemId, files: files, problem: problem.code.isUnreachable ? .filesLeftOffline : problem.text)
			return nil
		}
		left = nil
		await finish()
		messages.say(.itemChangesSaved)
		return itemId
	}

	/// While a file waits for its Item, the Server can refuse the Item. Then no file will ever arrive, and nothing is saved.
	private func isRefused(_ itemId: String, _ problem: RuntimeErrorCode) async -> Bool {
		// Core says it once. Whoever sends again later only hears that the Item is not there.
		isRefused = switch problem {
		case .notApplied: true
		// For an Item that was here before, it can also be the file that is gone.
		case .authorityMissing: if isNew { true } else { await core.item(itemId, of: accountId)?.vaultId != draft.vaultId }
		default: false
		}
		if isRefused {
			await finish()
			// What somebody wrote waits, but the files that they chose do not.
			let hadFiles = draft.files.contains { $0.chosen != nil }
			messages.problem(hadFiles ? "\(String(localized: .unsavedStatus)). \(String(localized: .formKeptFiles))" : .unsavedStatus)
		}
		return isRefused
	}

	private func isChanged(_ file: EntryFile) -> Bool {
		draft.removed.contains(file.id) || file.chosen != nil || start.files.first { $0.id == file.id }?.name != file.name
	}

	/// Sends again what did not arrive.
	func sendLeft() async -> String? {
		guard let left, !isSaving else { return nil }
		isSaving = true
		defer { isSaving = false }
		return isNew ? await send(left.files, of: left.itemId) : await finishFiles(of: left.itemId)
	}

	/// A new Item does not wait for its files. Whatever does not arrive stays here for another try.
	private func send(_ files: [EntryFile], of itemId: String) async -> String? {
		for (index, file) in files.enumerated() {
			switch await upload(file, to: itemId) {
			case .succeeded(.attachmentUploaded(let id, _)): noteArrival(file, id)
			case .succeeded:
				left = FilesLeft(itemId: itemId, files: Array(files[index...]), problem: .mobileErrorUnexpected)
				return nil
			case .failed(let error):
				if await isRefused(itemId, error.code) { return nil }
				left = FilesLeft(itemId: itemId, files: Array(files[index...]), problem: error.code.isUnreachable ? .filesLeftOffline : error.text)
				return nil
			}
		}
		left = nil
		await finish()
		messages.say(.itemSaved(title: draft[.title]))
		return itemId
	}

	private func noteArrival(_ file: EntryFile, _ id: String) {
		let stored = EntryFile(id: id, name: file.shownName, size: file.size)
		if let index = draft.files.firstIndex(where: { $0.id == file.id }) { draft.files[index] = stored }
		start.files.append(stored)
	}

	/// `vaultId` is where the Item has to be by then. If it is somewhere else, the Server hears nothing.
	private func changeFiles(of itemId: String, in vaultId: String?) async -> RuntimeError? {
		for file in draft.files {
			let index = { [self] in draft.files.firstIndex { $0.id == file.id } }
			if draft.removed.contains(file.id) {
				if case .failed(let error) = await core.request(.deleteAttachment(accountId: accountId, attachmentId: file.id, vaultId: vaultId)) { return error }
				if let index = index() { draft.files.remove(at: index) }
				draft.removed.remove(file.id)
				start.files.removeAll { $0.id == file.id }
			} else if file.chosen != nil {
				switch await upload(file, to: itemId, in: vaultId) {
				case .failed(let error): return error
				case .succeeded(.attachmentUploaded(let id, _)): noteArrival(file, id)
				case .succeeded: return RuntimeError(code: .invariantViolation, message: "")
				}
			} else if let before = start.files.first(where: { $0.id == file.id }), !file.shownName.isEmpty, before.name != file.shownName {
				let request = RuntimeRequest.renameAttachment(accountId: accountId, attachmentId: file.id, name: file.shownName, vaultId: vaultId)
				if case .failed(let error) = await core.request(request) { return error }
				if let index = start.files.firstIndex(where: { $0.id == file.id }) { start.files[index].name = file.name }
			}
		}
		return nil
	}

	private func upload(_ file: EntryFile, to itemId: String, in vaultId: String? = nil) async -> RuntimeOutcome {
		guard let chosen = file.chosen, let descriptor = chosen.descriptor() else {
			return .failed(RuntimeError(code: .sourceFailure, message: ""))
		}
		let request = RuntimeRequest.uploadAttachment(
			accountId: accountId, contentType: chosen.type, fileSize: "\(chosen.size)", itemId: itemId, name: file.shownName, vaultId: vaultId)
		return await core.request(request, file: descriptor)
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

struct FilesLeft {
	let itemId: String
	let files: [EntryFile]
	let problem: LocalizedStringResource
}

extension RuntimeErrorCode {
	fileprivate var isUnreachable: Bool { self == .connectionRequired || self == .retryableTransport }
}

extension EntryFile {
	/// Whoever leaves the name empty keeps the one that the file had.
	fileprivate var shownName: String {
		let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
		return name.isEmpty ? chosen?.name ?? "" : name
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
