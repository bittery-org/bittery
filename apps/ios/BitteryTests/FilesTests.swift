import Foundation
import Testing
@testable import Bittery

@MainActor
struct FilesTests {
	/// Takes files, and gives back the same few bytes.
	private actor FileCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private(set) var received: [Data] = []
		private let failsAt: Int?
		/// What it answers one after the other, once it has as many files as `failsAt`.
		private var failures: [RuntimeErrorCode]
		private let refuses: Bool
		/// The Item as everybody sees it afterwards.
		private var item: ItemProjection?
		private var viewers: [AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation] = []
		/// What Core keeps over a Lock.
		private(set) var draft: FormDraft?
		/// A file with this name is on its way until Bittery locks. The others arrive.
		private var held: Set<String> = []
		private var isLocked = false
		private(set) var isSending = false

		func hold(_ names: Set<String>) { (held, isLocked, isSending) = (names, false, false) }
		func lock() { isLocked = true }
		func show(_ item: ItemProjection?) {
			self.item = item
			for viewer in viewers { viewer.yield(.openItem(OpenItemProjection(accountId: "lena", item: item.map { OpenedItem(content: $0, listed: .github) }))) }
		}
		private func add(_ viewer: AsyncThrowingStream<RuntimeProjection?, any Error>.Continuation) {
			viewers.append(viewer)
			show(item)
		}

		init(failsAt: Int? = nil, _ failures: [RuntimeErrorCode] = [.connectionRequired], refuses: Bool = false, item: ItemProjection? = nil) {
			(self.failsAt, self.failures, self.refuses, self.item) = (failsAt, failures, refuses, item)
		}

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			switch request {
			case .keepDraft(_, let content, let place, let vaultId):
				if !isLocked { draft = FormDraft(content: content, place: place, vaultId: vaultId) }
				return .succeeded(.noted)
			case .dropDraft:
				if !isLocked { draft = nil }
				return .succeeded(.noted)
			case .readDraft: return .succeeded(.draftRead(draft: draft))
			case .recordActivity: return .succeeded(.activityRecorded)
			default: requests.append(request)
			}
			return switch request {
			case .checkItemDraft: .succeeded(refuses ? .itemDraftRefused(field: .title) : .itemDraftFits)
			case .deleteAttachment(_, let id, _): .succeeded(.attachmentDeleted(accountId: "lena", attachmentId: id))
			case .renameAttachment(_, let id, _, _): .succeeded(.attachmentRenamed(accountId: "lena", attachmentId: id))
			case .createItem, .updateItem, .moveItem: .succeeded(.accepted(itemId: "shop", operationId: "1", replicaRevision: "1"))
			default: .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		func request(_ request: RuntimeRequest, file: Int32) async -> RuntimeOutcome {
			let handle = FileHandle(fileDescriptor: file, closeOnDealloc: true)
			requests.append(request)
			if case .uploadAttachment(_, _, _, _, _, let name, _) = request, held.contains(name) {
				isSending = true
				while !isLocked { try? await Task.sleep(for: .milliseconds(2)) }
				return .failed(RuntimeError(code: .cancelled, message: ""))
			}
			if failsAt == received.count, !failures.isEmpty { return .failed(RuntimeError(code: failures.removeFirst(), message: "")) }
			if case .downloadAttachment = request {
				try? handle.write(contentsOf: Data("content".utf8))
				return .succeeded(.attachmentDownloaded(accountId: "lena", attachmentId: "a"))
			}
			received.append((try? handle.readToEnd()) ?? Data())
			return .succeeded(.attachmentUploaded(attachmentId: "stored-\(received.count)", replicaRevision: "1"))
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { stream in Task { await add(stream) } }
		}
	}

	private let folder = URL.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)

	private func file(_ name: String, _ text: String) throws -> EntryFile {
		try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
		let url = folder.appending(path: name)
		try Data(text.utf8).write(to: url)
		let chosen = try #require(ChosenFile(url))
		return EntryFile(id: name, name: chosen.name, size: chosen.size, chosen: chosen)
	}

	private func stored(_ id: String, _ name: String) -> AttachmentProjection {
		AttachmentProjection(
			accountId: "lena", attachmentId: id, contentType: "text/plain", createdAt: "", fileSize: 7, itemId: "shop", name: name,
			uploadedBy: "lena", vaultId: "privat")
	}

	private func shop(_ files: [AttachmentProjection]) -> ItemProjection {
		ItemProjection(
			accountId: "lena", attachments: files, changedBy: .you, createdAt: "", data: .login(data: PublicLoginItemData(title: "Shop")),
			editGuard: ItemEditGuard(contentId: "1", itemId: "shop", vaultId: "privat"), favorite: false, itemId: "shop",
			status: .authoritative, updatedAt: "", vaultId: "privat")
	}

	@Test func filesAreAddedRenamedAndRemovedBeforeTheItemIsSaved() async throws {
		let core = FileCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([stored("a", "a.txt"), stored("b", "b.txt")]))
		#expect(!model.isChanged)
		model.change { $0.files[0].name = "z.txt" }
		model.remove(model.draft.files[1], from: \.files, isEmpty: false)
		model.add(try file("c.txt", "hello"), to: \.files)
		#expect(model.isChanged)
		#expect(await model.save() == "shop")
		#expect(await core.requests == [
			.renameAttachment(accountId: "lena", attachmentId: "a", name: "z.txt"), .deleteAttachment(accountId: "lena", attachmentId: "b"),
			.uploadAttachment(accountId: "lena", contentType: "text/plain", fileSize: "5", itemId: "shop", name: "c.txt"),
		])
		#expect(await core.received == [Data("hello".utf8)])
	}

	/// Nobody in the Vault that it leaves gets to see what was written, and no file goes there.
	@Test func anItemGoesToItsNewVaultInOneChangeAndItsFilesFollow() async throws {
		let core = FileCore(failsAt: 0)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([stored("a", "a.txt")]))
		model.write(.title, "Shop at home")
		model.change { $0.vaultId = "home" }
		model.remove(model.draft.files[0], from: \.files, isEmpty: false)
		model.add(try file("c.txt", "hello"), to: \.files)
		#expect(await model.save() == nil)
		#expect(model.left?.files.map(\.name) == ["c.txt"] && !model.isChanged)
		#expect(await model.sendLeft() == "shop")
		let requests = await core.requests
		guard case .updateItem(_, _, _, "shop", _, "home") = requests.first else { return #expect(Bool(false)) }
		let upload = RuntimeRequest.uploadAttachment(
			accountId: "lena", contentType: "text/plain", fileSize: "5", itemId: "shop", name: "c.txt", vaultId: "home")
		#expect(Array(requests.dropFirst()) == [.deleteAttachment(accountId: "lena", attachmentId: "a", vaultId: "home"), upload, upload])
	}

	/// The Server refuses the Item while its file waits. Then nothing is saved, and no file will ever arrive.
	@Test(arguments: [true, false]) func aRefusedItemIsNotSavedAndNobodyIsAskedToSendItsFileAgain(isNew: Bool) async throws {
		for failures in [[RuntimeErrorCode.notApplied], [.connectionRequired, .authorityMissing]] {
			let messages = Messages()
			var refused = shop([])
			// What was refused is still in the list, for the person to decide about it.
			if isNew { refused.vaultId = "home" }
			let core = FileCore(failsAt: 0, failures, item: refused)
			let draft = EntryDraft(category: .login, vaultId: "home", title: "Shop")
			let model = isNew
				? EntryModel(core: core, accountId: "lena", messages: messages, draft: draft)
				: EntryModel(core: core, accountId: "lena", messages: messages, editing: shop([]))
			model.write(.title, "Shop at home")
			model.change { $0.vaultId = "home" }
			model.add(try file("c.txt", "hello"), to: \.files)
			#expect(await model.save() == nil)
			if failures.count > 1 {
				#expect(model.left != nil && !model.isRefused)
				#expect(await model.sendLeft() == nil)
			} else { #expect(model.left == nil) }
			#expect(model.isRefused)
			let said = messages.shown.map { String(localized: $0.text) }
			#expect(said == "\(String(localized: .unsavedStatus)). \(String(localized: .formKeptFiles))")
		}
	}

	@Test func aFileThatIsGoneDoesNotMeanThatTheItemIs() async throws {
		var moved = shop([])
		moved.vaultId = "home"
		let core = FileCore(failsAt: 0, [.authorityMissing], item: moved)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([]))
		model.change { $0.vaultId = "home" }
		model.add(try file("c.txt", "hello"), to: \.files)
		#expect(await model.save() == nil)
		#expect(model.left != nil && !model.isRefused)
	}

	@Test func anItemThatOnlyMovesTakesItsFilesAlong() async throws {
		let core = FileCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([]))
		model.change { $0.vaultId = "home" }
		model.add(try file("c.txt", "hello"), to: \.files)
		#expect(await model.save() == "shop")
		#expect(await core.requests.first == .moveItem(accountId: "lena", itemId: "shop", targetVaultId: "home"))
		#expect(await core.requests.count == 2)
	}

	@Test func aLineThatCoreRefusesLeavesTheFilesAsTheyAre() async {
		let core = FileCore(refuses: true)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([stored("a", "a.txt")]))
		model.write(.title, " ")
		model.remove(model.draft.files[0], from: \.files, isEmpty: false)
		#expect(await model.save() == nil)
		#expect(model.wrong == .title)
		#expect(await core.requests.count == 1)
	}

	@Test func whatWasDoneIsNotDoneAgainAfterAFailure() async throws {
		let core = FileCore(failsAt: 1)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([]))
		model.add(try file("one.txt", "1"), to: \.files)
		model.add(try file("two.txt", "2"), to: \.files)
		#expect(await model.save() == nil)
		#expect(model.isChanged)
		#expect(await model.save() == "shop")
		#expect(await core.received == [Data("1".utf8), Data("2".utf8)])
	}

	@Test func aNewItemIsSavedAndOnlyItsFileWaitsForAnotherTry() async throws {
		let core = FileCore(failsAt: 0)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat", title: "Shop"))
		model.add(try file("one.txt", "1"), to: \.files)
		#expect(await model.save() == nil)
		#expect(model.left?.itemId == "shop")
		#expect(model.left?.problem.key == LocalizedStringResource.filesLeftOffline.key)
		#expect(await model.sendLeft() == "shop")
		#expect(model.left == nil)
		#expect(await core.received == [Data("1".utf8)])
	}

	private func reopened(_ core: FileCore) async -> EntryModel? {
		await EntryModel.reopened(core: core, accountId: "lena", messages: Messages(), writable: ["privat", "home"])
	}

	/// Bittery locks while the first of `held` is on its way.
	private func lockWhileSending(_ core: FileCore, _ model: EntryModel, held: Set<String>) async {
		await core.hold(held)
		let saving = Task { await model.save() }
		while await !core.isSending { await Task.yield() }
		await model.keep()
		await core.lock()
		_ = await saving.value
		await core.hold([])
	}

	private func passport(_ core: FileCore, _ names: [String]) throws -> EntryModel {
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat", title: "Shop"))
		for name in names { model.add(try file(name, "1"), to: \.files) }
		return model
	}

	@Test(.timeLimit(.minutes(1))) func theFilesOfANewItemThatALockHasStoppedAreNamedUntilTheyAreHere() async throws {
		let core = FileCore()
		let model = try passport(core, ["one.txt", "two.txt", "three.txt"])
		await lockWhileSending(core, model, held: ["two.txt"])
		await core.show(shop([stored("stored-1", "one.txt")]))
		#expect(await core.draft?.place == .item(itemId: "shop"))

		// Nobody has done anything yet, and Bittery locks once more.
		await (try #require(await reopened(core))).keep()
		let again = try #require(await reopened(core))
		#expect(again.missing == ["two.txt", "three.txt"])
		#expect(!again.isNew && !again.isChanged)

		again.add(try file("three.txt", "3"), to: \.files)
		#expect(again.missing == ["two.txt"])
		again.add(try file("two.txt", "2"), to: \.files)
		#expect(again.missing.isEmpty)
		let before = await core.requests.count
		#expect(await again.save() == "shop")
		#expect(await core.requests.count == before + 2)
		#expect(await core.draft == nil)
		#expect(await reopened(core) == nil)
	}

	/// Its answer came after the Lock, so the form could not hear it any more.
	@Test(.timeLimit(.minutes(1))) func aFileThatHasArrivedAllTheSameIsNotMissing() async throws {
		let core = FileCore()
		await lockWhileSending(core, try passport(core, ["one.txt", "two.txt"]), held: ["one.txt"])
		await core.show(shop([]))
		let open = try #require(await reopened(core))
		let following = Task { await open.followArrivals() }
		#expect(open.missing == ["one.txt", "two.txt"])
		await core.show(shop([stored("x", "one.txt")]))
		while open.missing.count > 1, !Task.isCancelled { await Task.yield() }
		#expect(open.missing == ["two.txt"] && open.draft.files.map(\.name) == ["one.txt"] && !open.isChanged)
		following.cancel()

		await core.show(shop([stored("x", "one.txt"), stored("y", "two.txt")]))
		#expect(await reopened(core) == nil)
		#expect(await core.draft == nil)
	}

	@Test(.timeLimit(.minutes(1))) func nobodyIsAskedForTheFilesOfAnItemThatIsGone() async throws {
		let core = FileCore()
		await lockWhileSending(core, try passport(core, ["one.txt"]), held: ["one.txt"])
		await core.show(nil)
		#expect(await reopened(core) == nil)
		#expect(await core.draft == nil)
	}

	@Test(.timeLimit(.minutes(1))) func theFilesOfAnItemThatHasMovedAreMissingInItsNewVault() async throws {
		let core = FileCore(item: shop([stored("a", "one.txt"), stored("b", "b.txt")]))
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([stored("a", "one.txt"), stored("b", "b.txt")]))
		model.change { $0.vaultId = "home" }
		// The Item has another one with this name.
		model.add(try file("one.txt", "1"), to: \.files)
		await lockWhileSending(core, model, held: ["one.txt"])
		#expect(await core.draft?.vaultId == "home")
		let again = try #require(await reopened(core))
		#expect(again.missing == ["one.txt"] && !again.isChanged)
		await again.close()
		#expect(await reopened(core) == nil)
	}

	@Test func aNewNameAndAFileThatSomebodyHasTakenAwayAreThereAgainAfterALock() async throws {
		let core = FileCore(item: shop([stored("a", "a.txt"), stored("b", "b.txt")]))
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop([stored("a", "a.txt"), stored("b", "b.txt")]))
		model.change { $0.files[0].name = "z.txt" }
		model.remove(model.draft.files[1], from: \.files, isEmpty: false)
		await model.keep()
		let again = try #require(await reopened(core))
		#expect(again.draft.files[0].name == "z.txt" && again.draft.removed == ["b"] && again.missing.isEmpty)
	}

	@Test func anOpenedFileIsGoneOnceSomebodyClosesIt() async throws {
		let opened = OpenedFiles(core: FileCore(), folder: folder)
		#expect(await opened.open(stored("a", "../../passport.txt")) == nil)
		let url = try #require(opened.shown)
		#expect(url.lastPathComponent == "passport.txt")
		#expect(url.deletingLastPathComponent().standardizedFileURL == folder.standardizedFileURL)
		#expect(try Data(contentsOf: url) == Data("content".utf8))
		opened.shown = nil
		#expect(!FileManager.default.fileExists(atPath: folder.path))
	}

	@Test func aLockAndTheNextStartLeaveNothingOfIt() async throws {
		let opened = OpenedFiles(core: FileCore(), folder: folder)
		#expect(await opened.save(stored("a", "a.txt")) == nil)
		#expect(opened.saving != nil)
		opened.forget()
		#expect(opened.saving == nil)
		#expect(!FileManager.default.fileExists(atPath: folder.path))
		_ = try file("left.txt", "from a crash")
		OpenedFiles.emptyAtStart(folder)
		#expect(!FileManager.default.fileExists(atPath: folder.path))
	}

	/// The Emergency Kit before somebody has said where it goes. The dialog of the system cannot be cancelled in a test.
	@Test func whatTheAppMadeItselfLiesInTheSameFolderAndGoesWithIt() throws {
		let url = try #require(OpenedFiles.put(Data("kit".utf8), named: "kit.pdf", in: folder))
		#expect(url.deletingLastPathComponent().standardizedFileURL == folder.standardizedFileURL)
		#expect(try Data(contentsOf: url) == Data("kit".utf8))
		#expect(try folder.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true)
		OpenedFiles.empty(folder)
		#expect(!FileManager.default.fileExists(atPath: folder.path))
	}

	@Test func aFileThatDidNotArriveIsNotShown() async {
		let opened = OpenedFiles(core: FileCore(failsAt: 0), folder: folder)
		#expect(await opened.open(stored("a", "a.txt")) == .connectionRequired)
		#expect(opened.shown == nil && opened.opening == nil)
		#expect(!FileManager.default.fileExists(atPath: folder.path))
	}
}
