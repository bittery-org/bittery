import Foundation
import Testing
@testable import Bittery

extension ListedItem {
	static let github = ListedItem(
		category: .login, detail: .text("lena-brandt"), favorite: true, itemId: "github", status: .authoritative,
		steps: [.username, .password, .code], title: "GitHub", vaultId: "privat", website: "github.com")
}

@MainActor
struct ItemsTests {
	private actor Trash: CoreClient {
		private(set) var deleted: [String] = []
		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			guard case .permanentlyDeleteItem("a", let id) = request else { return .failed(RuntimeError(code: .invariantViolation, message: "")) }
			if id == "stuck" { return .failed(RuntimeError(code: .accessDenied, message: "")) }
			deleted.append(id)
			return .succeeded(.accepted(itemId: id, operationId: "1", replicaRevision: "1"))
		}
		nonisolated func observe(_ asked: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			guard case .itemList("a", .trash, _, _) = asked else { return AsyncThrowingStream { $0.finish(throwing: CoreFailure(code: .invariantViolation)) } }
			let items = [("one", "own"), ("read", "guest"), ("stuck", "own"), ("two", "own")].map {
				ListedItem(category: .login, favorite: false, itemId: $0.0, status: .authoritative, steps: [], title: $0.0, vaultId: $0.1)
			}
			let list = ItemListProjection(accountId: "a", sections: [ItemSection(items: items)], sorting: .byName, unreadable: 0, usedSections: 0)
			return AsyncThrowingStream { $0.yield(.itemList(list)); $0.finish() }
		}
	}

	@Test func emptyingTheTrashLeavesWhatSomebodyOnlyReadsAndGoesOnAfterAProblem() async {
		func vault(_ id: String, _ role: VaultRole) -> VaultProjection {
			VaultProjection(color: .blue, keyRotationDue: false, members: [], name: id, role: role, vaultId: id, vaultType: .team)
		}
		let (core, messages) = (Trash(), Messages())
		let model = TrashModel(core: core, accountId: "a", messages: messages)
		await model.watch()
		model.doomed = model.deletable(in: [vault("own", .owner), vault("guest", .readOnly)])
		#expect(model.doomed.map(\.itemId) == ["one", "stuck", "two"])
		await model.deleteForGood()
		#expect(await core.deleted == ["one", "two"])
		#expect(messages.shown?.isProblem == true)
	}

	/// Two Items came back, and the Vault of a third is gone.
	private actor Restored: CoreClient {
		private(set) var vaultIds: [String?] = []
		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			guard case .saveNewerItems("a", let vaultId) = request else { return .failed(RuntimeError(code: .invariantViolation, message: "")) }
			vaultIds.append(vaultId)
			return .succeeded(vaultId == nil ? .newerItemsSaved(left: 1, saved: 2) : .newerItemsSaved(left: 0, saved: 1))
		}
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { .init { $0.finish() } }
	}

	@Test func whatTheServerHasLostGoesBackInOneStepAndTheRestIsAskedAbout() async {
		let (core, messages) = (Restored(), Messages())
		let model = UnsavedModel(core: core, accountId: "a", messages: messages)
		await model.saveNewer()
		#expect(model.isLeft && messages.shown?.isProblem == false)
		await model.saveNewer(in: "own")
		#expect(!model.isLeft)
		#expect(await core.vaultIds == [nil, "own"])
	}

	@Test func aChangeThatOnlyWaitsWasNotRefused() {
		#expect(unsavedReason("server_is_older") == .unsavedReasonServerOlder)
		#expect(unsavedReason("vault_key_unconfirmed") == .unsavedReasonKeyUnconfirmed)
		#expect(unsavedReason("something_new") == .unsavedReasonRefused)
	}

	/// Answers each search when the test says so.
	private actor SlowSearch: CoreClient {
		private var waiting: [String: CheckedContinuation<Void, Never>] = [:]
		private(set) var used: [String] = []

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			switch request {
			case .searchItems(_, let query, _):
				await withCheckedContinuation { waiting[query] = $0 }
				return .succeeded(
					.itemsFound(
						found: ItemSearchResult(
							deleted: [], elsewhere: [], elsewhereCount: 0, here: [], hereCount: 0, isPlaceMeant: false, marked: query,
							near: [], tags: [], vaults: [])))
			case .readItemValue(_, _, let step): return .succeeded(.itemValueRead("the \(step.rawValue)"))
			case .itemTotp: return .succeeded(.itemTotp(code: "757566"))
			case .noteItemUsed(_, let id):
				used.append(id)
				return .succeeded(.noted)
			default: return .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		func isAsked(_ query: String) -> Bool { waiting[query] != nil }

		func answer(_ query: String) async {
			while waiting[query] == nil, !Task.isCancelled { await Task.yield() }
			waiting.removeValue(forKey: query)?.resume()
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	@Test(.timeLimit(.minutes(1))) func onlyTheAnswerToTheLastLettersCounts() async {
		let core = SlowSearch()
		let model = SearchModel(core: core, accountId: "lena")
		model.query = "g"
		let first = Task { await model.search(in: nil) }
		await core.answer("g")
		await first.value
		#expect(model.foundFor == "g")
		model.query = "gi"
		let second = Task { await model.search(in: nil) }
		while await !core.isAsked("gi"), !Task.isCancelled { await Task.yield() }
		model.query = "git"
		let third = Task { await model.search(in: nil) }
		await core.answer("git")
		await third.value
		await core.answer("gi")
		await second.value
		#expect(model.foundFor == "git")
		model.query = ""
		#expect(model.found == nil)
	}

	@Test func aCopySaysWhetherItIsSecretAndWhatComesNext() async {
		let core = SlowSearch()
		var copied: [(String, Bool)] = []
		let copier = Copier(core: core, accountId: "lena", messages: Messages()) { copied.append(($0, $1)) }
		await copier.copy(.username, of: .github)
		#expect(copied.last?.0 == "the username" && copied.last?.1 == false)
		#expect(copier.next?.step == .password)
		await copier.copy(.password, of: .github)
		#expect(copied.last?.1 == true && copier.next?.step == .code)
		await copier.copy(.code, of: .github)
		#expect(copied.last?.0 == "757566" && copied.last?.1 == true && copier.next == nil)
		#expect(await core.used == ["github", "github", "github"])
	}

	@Test func theOrderIsRememberedApartForAVaultAndForEverything() throws {
		let store = try #require(UserDefaults(suiteName: "test.\(UUID().uuidString)"))
		let all = ItemsModel(core: FakeCore(), accountId: "lena", place: .everything, store: store)
		#expect(all.sorting == nil)
		all.choose(.byChange)
		#expect(ItemsModel(core: FakeCore(), accountId: "lena", place: .favorites, store: store).sorting == .byChange)
		#expect(ItemsModel(core: FakeCore(), accountId: "lena", place: .vault(vaultId: "a"), store: store).sorting == nil)
	}

	private actor Signs: CoreClient {
		private(set) var asked: [String] = []
		func request(_: RuntimeRequest) -> RuntimeOutcome { .failed(RuntimeError(code: .invariantViolation, message: "")) }
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { .init { $0.finish() } }
		func picture(_ url: String) -> Data? {
			asked.append(url)
			return nil
		}
	}

	@Test func onlySoManyPicturesStayInTheMemory() async {
		let core = Signs()
		let pictures = Pictures(core: core, iconServer: "https://bittery.example")
		for number in 0..<400 { _ = await pictures.load("\(number).example") }
		_ = await pictures.load("0.example")
		#expect(await core.asked.count == 400)
		_ = await pictures.load("one-more.example")
		_ = await pictures.load("0.example")
		#expect(await core.asked.count == 402)
	}

	@Test func whoeverTurnedTheIconsOffSendsNoRequestForOne() async {
		let core = Signs()
		var account = AccountStatus.lena
		#expect(account.iconServer == "https://bittery.brandt.example")
		account.hidesWebsiteIcons = true
		let pictures = Pictures(core: core, iconServer: account.iconServer)
		#expect(await pictures.load("github.com") == nil)
		#expect(await core.asked.isEmpty)
	}

	@Test func theTrashCountsTheDaysThatAreLeft() throws {
		let now = try Date("2026-12-24T12:00:00Z", strategy: .iso8601)
		#expect(TrashModel.daysLeft("2026-12-24T11:00:00.123Z", now: now) == 90)
		#expect(TrashModel.daysLeft("2026-09-26T11:00:00Z", now: now) == 1)
		#expect(TrashModel.daysLeft("2026-01-01T00:00:00Z", now: now) == 0)
	}

	@Test func aPictureIsReadAsOnTheWeb() throws {
		func square(_ color: (UInt8, UInt8, UInt8), from: Int, to: Int) -> [UInt8] {
			(0..<48 * 48).flatMap { at -> [UInt8] in
				let isIn = (from..<to).contains(at % 48) && (from..<to).contains(at / 48)
				return isIn ? [color.0, color.1, color.2, 255] : [0, 0, 0, 0]
			}
		}
		let own = try #require(PictureLook(premultiplied: square((255, 255, 255), from: 0, to: 48), originalWidth: 64))
		#expect(own.kind == .own && own.isPale && own.size == 1.02)
		let dark = try #require(PictureLook(premultiplied: square((20, 20, 20), from: 12, to: 36), originalWidth: 64))
		#expect(dark.kind == .dark && dark.left == dark.top)
		let red = try #require(PictureLook(premultiplied: square((230, 20, 20), from: 12, to: 36), originalWidth: 64))
		#expect(red.kind == .mark && red.tint == 0.02 && red.brightness > 1)
		#expect(PictureLook(premultiplied: square((0, 0, 0), from: 0, to: 0), originalWidth: 64) == nil)
	}
}
