import Foundation
import Testing
@testable import Bittery

@MainActor
struct EntryTests {
	/// Says what the test wants about the form, and keeps what was asked.
	private actor FormCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private let saved: RuntimeResponse

		init(saved: RuntimeResponse = .accepted(itemId: "new", operationId: "1", replicaRevision: "1")) { self.saved = saved }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			requests.append(request)
			switch request {
			case .createItem, .updateItem: return .succeeded(saved)
			case .suggestItemValues(_, _, let line):
				var found = ItemSuggestions(usernames: ["lena@brandt.example"])
				switch line {
				case .loginTitle("netflix.com"): (found.title, found.website) = ("Netflix", "netflix.com")
				case .loginTitle(let text): found.website = text == "Netflix" ? "netflix.com" : ""
				case .website: found.title = "Netflix"
				default: break
				}
				return .succeeded(.itemValuesSuggested(suggestions: found))
			case .readTotpLink:
				let setup = TotpSetup(accountName: "alice", algorithm: .sha1, digits: 8, issuer: "Example", period: 30, secret: "JBSWY3DPEHPK3PXP")
				return .succeeded(.totpLinkRead(setup: setup))
			default: return .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	private func new(_ category: ItemCategory = .login, _ core: FormCore = FormCore()) -> EntryModel {
		EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: category, vaultId: "privat"))
	}

	/// What Core answers comes a moment later.
	private func until(_ isTrue: () -> Bool) async { while !isTrue() { await Task.yield() } }

	@Test(.timeLimit(.minutes(1))) func aNameBringsItsWebsiteUntilSomebodyWritesOneThemselves() async {
		let model = new()
		model.write(.title, "Netflix")
		await until { model.draft[.website] == "netflix.com" }
		model.write(.website, "mine.example")
		await until { model.draft[.title] == "Netflix" }
		model.write(.title, "Bakery")
		for _ in 0..<50 { await Task.yield() }
		#expect(model.draft[.website] == "mine.example")
		#expect(model.draft[.title] == "Bakery")
	}

	@Test func aWebsiteWrittenAsTheNameIsBothOnceSomebodyGoesOn() async {
		let model = new()
		model.write(.title, "netflix.com")
		#expect(model.draft[.title] == "netflix.com")
		await model.finishName()
		#expect(model.draft[.title] == "Netflix")
		#expect(model.draft[.website] == "netflix.com")
	}

	@Test(.timeLimit(.minutes(1))) func aLinkForOneTimeCodesFillsInAllItKnows() async {
		let model = new(.authenticator)
		model.write(.codeKey, "otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&digits=8")
		await until { model.draft[.codeKey] == "JBSWY3DPEHPK3PXP" }
		#expect(model.draft[.title] == "Example")
		#expect(model.draft[.codeAccount] == "alice")
		#expect(model.draft.code.digits == 8)
		#expect(model.draft.lines.contains(.codeKind))
	}

	@Test func aLineThatCannotBeRightIsNamedAndTheFormStaysOpen() async {
		let model = new(.creditCard, FormCore(saved: .itemDraftRefused(field: .cardNumber)))
		model.write(.cardNumber, "4242")
		#expect(await model.save() == nil)
		#expect(model.wrong == .cardNumber)
		model.write(.cardNumber, "4242 4")
		#expect(model.wrong == nil)
	}

	@Test func aLineGoesWhenTheFormIsSavedAndCanBeBroughtBackUntilThen() {
		let model = editing(EditableLogin(notes: "Ring twice"))
		#expect(!model.isChanged)
		model.remove(.text(.notes))
		#expect(model.isChanged)
		#expect(login(model.draft).notes == nil)
		model.bringBack(TextName.notes.rawValue)
		#expect(!model.isChanged)
		#expect(login(model.draft).notes == "Ring twice")
	}

	@Test func theKeyOfTheCodesIsOnlyNamedWhenSomebodyChangesIt() {
		let model = editing(EditableLogin(hasTotp: true))
		#expect(login(model.draft).totpSecret == nil)
		model.write(.codeKey, "ABCD")
		#expect(login(model.draft).totpSecret == "ABCD")
		model.write(.codeKey, "")
		model.remove(.text(.codeKey))
		#expect(login(model.draft).totpSecret == "")
	}

	@Test func anotherKindKeepsTheNameTheNoteAndTheTags() {
		let model = new()
		model.write(.title, "Door")
		model.change { ($0.tags, $0.lines) = (["House"], [.tags]) }
		model.startOver(as: .creditCard, holder: "Lena Brandt")
		#expect(model.draft[.title] == "Door")
		#expect(model.draft.tags == ["House"])
		#expect(model.draft[.holder] == "Lena Brandt")
	}

	@Test(arguments: [("4242424242424242", "4242 4242 4242 4242"), ("378282246310005", "3782 822463 10005"), ("42425", "4242 5")])
	func aCardNumberStandsInItsGroups(typed: String, shown: String) {
		#expect(shownCardNumber(typed) == shown)
		#expect(shownCardNumber(shown) == shown)
	}

	@Test func theLineInADateComesAndGoesByItself() {
		#expect(shownExpiry("08", after: "0") == "08 / ")
		#expect(shownExpiry("08 / ", after: "08 / 2") == "08")
		#expect(shownExpiry("0829") == "08 / 29")
		#expect(shownExpiry("08/2029") == "08 / 29")
	}

	@Test func aBirthdayIsWrittenAsPeopleDoAndStoredAsCoreKnowsIt() {
		let shown = Birthday.shown("1984-05-14")
		#expect(Birthday.stored(shown) == "1984-05-14")
		#expect(Birthday.grouped(shown.filter(\.isNumber), after: "") == shown)
		#expect(Birthday.shown("in May") == "in May")
		#expect(Birthday.stored("in May") == "in May")
	}

	@Test(.timeLimit(.minutes(1))) func whatSomebodyDeletesClosesItsPageAndCanBeTakenBack() async {
		let core = OneItem(shop())
		let messages = Messages()
		let model = OpenItemModel(core: core, accountId: "lena", itemId: "shop", messages: messages)
		let watching = Task { await model.watch() }
		await until { model.item != nil }
		await model.trash()
		#expect(model.isGone)
		messages.shown?.undo?()
		while await core.requests.count < 2 { await Task.yield() }
		#expect(await core.requests == [
			.trashItem(accountId: "lena", itemId: "shop"), .restoreItem(accountId: "lena", itemId: "shop"),
		])
		watching.cancel()
	}

	private actor OneItem: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private let item: ItemProjection

		init(_ item: ItemProjection) { self.item = item }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			requests.append(request)
			return .succeeded(.accepted(itemId: item.itemId, operationId: "1", replicaRevision: "1"))
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			let (stream, watcher) = AsyncThrowingStream.makeStream(of: RuntimeProjection?.self)
			watcher.yield(.openItem(OpenItemProjection(accountId: "lena", item: OpenedItem(content: item, listed: .github))))
			return stream
		}
	}

	private struct EditableLogin { var notes: String?, hasTotp = false }

	private func editing(_ login: EditableLogin) -> EntryModel {
		EntryModel(core: FormCore(), accountId: "lena", messages: Messages(), editing: shop(login))
	}

	private func shop(_ login: EditableLogin = EditableLogin()) -> ItemProjection {
		var data = PublicLoginItemData(title: "Shop")
		(data.notes, data.password, data.url) = (login.notes, "secret", "https://shop.example/")
		return ItemProjection(
			accountId: "lena", changedBy: .you, createdAt: "2026-01-01T00:00:00Z", data: .login(data: data),
			editGuard: ItemEditGuard(contentId: "1", itemId: "shop", vaultId: "privat"), favorite: false, hasTotp: login.hasTotp,
			itemId: "shop", status: .authoritative, updatedAt: "2026-01-01T00:00:00Z", vaultId: "privat")
	}

	private func login(_ draft: EntryDraft) -> EditableLoginItemData {
		guard case .login(let data) = draft.written else { return EditableLoginItemData(title: "") }
		return data
	}
}
