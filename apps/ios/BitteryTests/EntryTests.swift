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
	private func until(_ isTrue: () -> Bool) async { while !isTrue(), !Task.isCancelled { await Task.yield() } }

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

	@Test func aPasskeyGoesWithTheFormAndNotBefore() async throws {
		let core = FormCore(saved: .accepted(itemId: "shop", operationId: "1", replicaRevision: "1"))
		var login = PublicLoginItemData(title: "Shop")
		login.passkeys = ["first", "second"].map {
			PublicPasskey(
				algorithm: -7, createdAt: "", credentialId: $0, publicKey: "", rpId: "shop.example", rpName: "Shop", signCount: 0, transports: [],
				userDisplayName: "", userHandle: "", userName: "lena")
		}
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: shop(data: .login(data: login), hasTotp: false))
		model.remove(login.passkeys[0])
		#expect(model.isChanged)
		model.bringBack("first")
		#expect(!model.isChanged)
		model.remove(login.passkeys[1])
		#expect(await model.save() == "shop")
		let sent = await core.requests.compactMap { if case .updateItem(_, _, _, _, let removed, _) = $0 { removed } else { nil } }
		#expect(sent == [["second"]])
	}

	@Test func onlyAPasswordThatBitteryMadeIsNotedWhenItIsSaved() async {
		for (isMade, count) in [(true, 1), (false, 0)] {
			let core = FormCore()
			let model = new(.login, core)
			model.write(.title, "Shop")
			model.use(made: "made")
			if !isMade { model.write(.password, "mine") }
			#expect(await model.save() == "new")
			let noted = await core.requests.filter { if case .noteMadePassword(_, _, "made", nil) = $0 { true } else { false } }
			#expect(noted.count == count)
		}
	}

	/// Holds the answer back until the test has written on.
	private actor WaitingCore: CoreClient {
		private(set) var isAsked = false
		private var answer: CheckedContinuation<Void, Never>?

		func go() { answer?.resume() }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			guard case .createItem = request else { return .failed(RuntimeError(code: .invariantViolation, message: "")) }
			await withCheckedContinuation { (answer, isAsked) = ($0, true) }
			return .succeeded(.accepted(itemId: "new", operationId: "1", replicaRevision: "1"))
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { await self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	@Test(.timeLimit(.minutes(1))) func nobodyWritesIntoAFormThatIsOnItsWay() async {
		let core = WaitingCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .secureNote, vaultId: "privat", title: "Door"))
		model.write(.note, "Below the mat")
		let saving = Task { await model.save() }
		while await !core.isAsked, !Task.isCancelled { await Task.yield() }
		model.write(.note, "In the shed")
		model.change { $0.tags = ["House"] }
		// It would close with the form and be gone.
		#expect(model.draft[.note] == "Below the mat" && model.draft.tags.isEmpty)
		await core.go()
		#expect(await saving.value == "new")
	}

	/// Whoever changes only the name must find everything else as it was, also what the form does not show.
	@Test func aFormThatNobodyTouchesSaysWhatTheItemSaid() throws {
		let fields = [CustomField(id: "f", label: "Number", type: .text, value: "4711")]
		let address = Address(city: "Kassel", country: "DE", id: "a", state: "Hessen", street: "Weg 1", zip: "34117")
		let phone = PhoneNumber(id: "p", label: "Shop", number: "0551")
		var login = PublicLoginItemData(title: "All")
		(login.customFields, login.tags, login.note, login.notes) = (fields, ["Travel"], "old", "new")
		(login.username, login.password, login.url, login.urls) = ("lena", "secret", "https://a.example/", ["https://b.example/in", "c.example"])
		login.passwordHistory = [PasswordHistoryEntry(changedAt: "2025-01-01T00:00:00Z", password: "older")]
		(login.totpIssuer, login.totpAccountName, login.totpAlgorithm) = ("Service", "lena", .sha256)
		(login.totpDigits, login.totpPeriod) = (8, 60)
		var plain = login
		(plain.totpAlgorithm, plain.totpDigits, plain.totpPeriod) = (nil, nil, nil)
		let note = SecureNoteItemData(customFields: fields, note: "a\nb", notes: "more", tags: ["Travel"], title: "All")
		var card = CreditCardItemData(title: "All")
		(card.customFields, card.tags, card.notes, card.billingAddress) = (fields, ["Travel"], "new", "Weg 1")
		(card.cardNumber, card.expiryDate, card.cvv, card.pin) = ("4111 1111 1111 1112", "some day", "123", "4711")
		(card.cardholderName, card.totpSecret, card.totpIssuer) = ("Lena", "KEY", "Service")
		var person = IdentityItemData(title: "All")
		(person.customFields, person.tags, person.notes, person.addresses) = (fields, ["Travel"], "new", [address])
		(person.phoneNumbers, person.firstName, person.middleName, person.lastName) = ([phone], "Lena", "Maria", "Brandt")
		(person.email, person.dateOfBirth, person.ssn) = ("lena@brandt.example", "14.05.1984", "1")
		(person.passportNumber, person.driversLicense, person.identityCardNumber) = ("2", "3", "4")
		(person.totpIssuer, person.totpDigits) = ("Service", 8)
		var code = AuthenticatorItemData(title: "All", totpSecret: "")
		(code.customFields, code.tags, code.notes, code.linkedItemId) = (fields, ["Travel"], "new", "other")
		(code.totpIssuer, code.totpAccountName, code.totpAlgorithm) = ("Service", "lena", .sha512)
		(code.totpDigits, code.totpPeriod) = (7, 90)

		for item in [PublicItemDraft.login(data: login), .login(data: plain), .secureNote(data: note), .creditCard(data: card), .identity(data: person), .authenticator(data: code)] {
			let written = EntryDraft(shop(data: item, hasTotp: true)).written
			let says = try said(written)
			// Core counts these as untouched. `item_form.rs` has the tests for it.
			var expected = try said(try same(item))
			for shownShort in ["url", "urls"] where says[shownShort] != nil { expected[shownShort] = says[shownShort] }
			#expect(NSDictionary(dictionary: says) == NSDictionary(dictionary: expected), "\(item.category)")
		}
	}

	private func said(_ draft: EditableItemDraft) throws -> [String: Any] {
		let json = try JSONSerialization.jsonObject(with: JSONEncoder().encode(draft)) as? [String: Any]
		return try #require(json?["data"] as? [String: Any])
	}

	private func same(_ item: PublicItemDraft) throws -> EditableItemDraft {
		switch item {
		case .login(let was):
			var data = EditableLoginItemData(title: was.title)
			(data.customFields, data.tags, data.note, data.notes) = (was.customFields, was.tags, was.note, was.notes)
			(data.username, data.password, data.url, data.urls) = (was.username, was.password, was.url, was.urls)
			(data.totpIssuer, data.totpAccountName) = (was.totpIssuer, was.totpAccountName)
			(data.totpAlgorithm, data.totpDigits, data.totpPeriod) = (was.totpAlgorithm, was.totpDigits, was.totpPeriod)
			return .login(data: data)
		case .secureNote(let data): return .secureNote(data: data)
		case .creditCard(let data): return .creditCard(data: data)
		case .identity(let data): return .identity(data: data)
		case .authenticator(let data): return .authenticator(data: data)
		}
	}

	@Test func anotherKindKeepsTheNameTheNoteAndTheTags() {
		let model = new()
		model.write(.title, "Door")
		model.write(.notes, "Below the mat")
		model.change { ($0.tags, $0.lines) = (["House"], [.tags]) }
		model.startOver(as: .creditCard, holder: "Lena Brandt")
		#expect(model.draft[.title] == "Door")
		#expect(model.draft[.notes] == "Below the mat")
		#expect(model.draft.tags == ["House"])
		#expect(model.draft[.holder] == "Lena Brandt")
		#expect(!model.hidesSomething)
	}

	@Test func theTextOfANoteAndTheNoteOfAnItemAreTheSameToWhoeverWroteThem() {
		let model = new()
		model.write(.notes, "Below the mat")
		model.startOver(as: .secureNote, holder: "")
		#expect(model.draft[.note] == "Below the mat")
		model.write(.note, "In the shed")
		model.startOver(as: .login, holder: "")
		#expect(model.draft[.notes] == "In the shed")
		#expect(model.draft.lines.contains(.text(.notes)))
		#expect(!model.hidesSomething)
	}

	/// Nothing that somebody typed may vanish without a word.
	@Test func whatAnotherKindHasNoLineForComesBackWithTheFirstOne() {
		let model = new()
		model.write(.password, "secret")
		model.change { $0.websites = [Website(url: "shop.example")] }
		model.startOver(as: .secureNote, holder: "")
		#expect(model.hidesSomething)
		#expect(model.isChanged)
		model.startOver(as: .login, holder: "")
		#expect(model.draft[.password] == "secret")
		#expect(model.draft.websites.map(\.url) == ["shop.example"])
		#expect(!model.hidesSomething)
	}

	@Test func anotherKindAloneIsNoChange() {
		let model = new()
		for kind in [ItemCategory.identity, .creditCard, .login, .identity] {
			model.startOver(as: kind, holder: "Lena Brandt")
			#expect(!model.isChanged, "\(kind)")
		}
	}

	@Test(arguments: [("4242424242424242", "4242 4242 4242 4242"), ("378282246310005", "3782 822463 10005"), ("42425", "4242 5")])
	func aCardNumberStandsInItsGroups(typed: String, shown: String) {
		#expect(shownCardNumber(typed) == shown)
		#expect(shownCardNumber(shown) == shown)
	}

	@Test(arguments: [("some day", "some day"), ("08/2029", "08 / 29"), ("8/29", "08 / 29"), ("0829", "08 / 29"), ("08/1999", "08/1999"), ("829", "829")])
	func anExpiryDateThatNobodyWritesLikeThatIsShownAsItIs(stored: String, shown: String) {
		#expect(Stored.expiryDate(stored) == shown)
	}

	@Test(arguments: [("4111-1111", "4111 1111"), ("see app", "see app"), ("12345678901234567890", "12345678901234567890"), ("4111 x", "4111 x")])
	func aCardNumberThatNobodyWritesLikeThatIsShownAsItIs(stored: String, shown: String) {
		#expect(Stored.cardNumber(stored) == shown)
	}

	@Test func theLineInADateComesAndGoesByItself() {
		#expect(shownExpiry("08", after: "0") == "08 / ")
		#expect(shownExpiry("08 / ", after: "08 / 2") == "08")
		#expect(shownExpiry("0829", after: "") == "08 / 29")
	}

	@Test func aBirthdayIsWrittenAsPeopleDoAndStoredAsCoreKnowsIt() {
		let shown = Birthday.shown("1984-05-14")
		#expect(Birthday.stored(shown) == "1984-05-14")
		#expect(Birthday.grouped(shown.filter(\.isNumber), after: "") == shown)
		#expect(Birthday.shown("in May") == "in May")
		#expect(Birthday.stored("in May") == "in May")
	}

	@Test func whoeverLooksAtOneSecretSeesNoOther() {
		let model = OpenItemModel(core: FormCore(), accountId: "lena", itemId: "shop", messages: Messages())
		model.toggle("number")
		#expect(model.shown == ["number"])
		model.toggle("pin")
		model.toggle("number")
		#expect(model.shown == ["pin"])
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
		while await core.requests.count < 2, !Task.isCancelled { await Task.yield() }
		#expect(await core.requests == [
			.trashItem(accountId: "lena", itemId: "shop"), .restoreItem(accountId: "lena", itemId: "shop"),
		])
		watching.cancel()
	}

	/// Another Device has deleted it, or it has moved to another Account. What was not saved keeps its page for the question.
	@Test(.timeLimit(.minutes(1))) func anItemThatIsInTheTrashNowClosesItsPage() async {
		for isUnsaved in [false, true] {
			var item = shop()
			item.deletedAt = "2026-12-26T00:00:00Z"
			if isUnsaved { item.unsaved = UnsavedMark(itemCount: 1, operationId: "1", rejectionCode: "item_deleted") }
			let model = OpenItemModel(core: OneItem(item), accountId: "lena", itemId: "shop", messages: Messages())
			let watching = Task { await model.watch() }
			await until { model.item != nil }
			#expect(model.isGone == !isUnsaved)
			watching.cancel()
		}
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
		return shop(data: .login(data: data), hasTotp: login.hasTotp)
	}

	private func shop(data: PublicItemDraft, hasTotp: Bool) -> ItemProjection {
		ItemProjection(
			accountId: "lena", changedBy: .you, createdAt: "2026-01-01T00:00:00Z", data: data,
			editGuard: ItemEditGuard(contentId: "1", itemId: "shop", vaultId: "privat"), favorite: false, hasTotp: hasTotp,
			itemId: "shop", status: .authoritative, updatedAt: "2026-01-01T00:00:00Z", vaultId: "privat")
	}

	private func login(_ draft: EntryDraft) -> EditableLoginItemData {
		guard case .login(let data) = draft.written else { return EditableLoginItemData(title: "") }
		return data
	}

	@Test(arguments: [
		("shop.example", "https://shop.example"), ("https://shop.example/a", "https://shop.example/a"),
		("http://nas.home:8080/", "http://nas.home:8080/"), ("HTTPS://nas.home:5001", "HTTPS://nas.home:5001"),
	])
	func aWebsiteOpensWhereItIs(url: String, page: String) {
		var data = PublicLoginItemData(title: "Shop")
		data.url = url
		#expect(OpenedItem(content: shop(data: .login(data: data), hasTotp: false), listed: .github).page?.absoluteString == page)
	}

	/// The rest of it can be a secret, and the Server hears nothing of that. The same table is in the tests for Android.
	@Test(arguments: [
		("shop.example", "shop.example"), (" https://www.shop.example/login ", "www.shop.example"),
		("https://intern.kunde.example/reset?token=abc.def", "intern.kunde.example"), ("shop.example?token=abc.def", "shop.example"),
		("shop.example#abc.def", "shop.example"), ("https://lena:secret@shop.example/", "shop.example"), ("lena@shop.example", "shop.example"),
		("http://nas.home:5001/photos", "nas.home"), ("netflix", nil), ("https://", nil), ("two words.example", nil), ("", nil),
	] as [(String, String?)])
	func onlyTheNameOfAWebsiteIsAskedForItsPicture(website: String, host: String?) {
		#expect(hostIn(website) == host)
	}

	/// Keeps one form over a Lock, as Core does.
	private actor KeepingCore: CoreClient {
		private(set) var draft: FormDraft?
		private(set) var saved: [RuntimeRequest] = []
		private(set) var uses = 0
		private let item: ItemProjection?
		private let isSlow: Bool
		private(set) var isAsked = false
		/// Core has taken the change, and its answer is on the way until the test lets it go.
		private(set) var isTaking = false
		private var holdsAnswer = false
		private var holdsFile = false
		private(set) var isDropping = false
		private var holdsDrop = false
		func hold(answer: Bool = false, file: Bool = false, drop: Bool = false) { (holdsAnswer, holdsFile, holdsDrop) = (answer, file, drop) }

		func request(_: RuntimeRequest, file: Int32) async -> RuntimeOutcome {
			close(file)
			while holdsFile { try? await Task.sleep(for: .milliseconds(5)) }
			// The Lock ends it.
			return .failed(RuntimeError(code: .cancelled, message: ""))
		}

		init(item: ItemProjection? = nil, isSlow: Bool = false) { (self.item, self.isSlow) = (item, isSlow) }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			if isSlow, case .keepDraft(_, let content, let place, let vaultId) = request {
				isAsked = true
				try? await Task.sleep(for: .milliseconds(100))
				draft = FormDraft(content: content, place: place, vaultId: vaultId)
				// Whoever has stopped waiting does not hear that it is kept.
				return Task.isCancelled ? .failed(RuntimeError(code: .cancelled, message: "")) : .succeeded(.noted)
			}
			switch request {
			case .keepDraft(_, let content, let place, let vaultId): draft = FormDraft(content: content, place: place, vaultId: vaultId)
			case .dropDraft:
				isDropping = true
				while holdsDrop { try? await Task.sleep(for: .milliseconds(5)) }
				draft = nil
			case .recordActivity("lena"):
				uses += 1
				return .succeeded(.activityRecorded)
			case .readDraft: return .succeeded(.draftRead(draft: draft))
			case .checkItemDraft: return .succeeded(.itemDraftFits)
			case .updateItem, .createItem:
				saved.append(request)
				isTaking = true
				while holdsAnswer { try? await Task.sleep(for: .milliseconds(5)) }
				return .succeeded(.accepted(itemId: "shop", operationId: "1", replicaRevision: "1"))
			default: return .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
			return .succeeded(.noted)
		}

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { stream in
				Task {
					stream.yield(.openItem(OpenItemProjection(accountId: "lena", item: item.map { OpenedItem(content: $0, listed: .github) })))
					stream.finish()
				}
			}
		}
	}

	@Test func whatSomebodyWasWritingIsThereAgainAfterALock() async throws {
		let core = KeepingCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat"))
		await model.keep()
		#expect(await core.draft == nil)
		model.write(.title, "Shop")
		model.write(.password, "half a pass")
		model.change { $0.websites = [Website(url: "shop.example")] }
		await model.keep()
		#expect(await core.draft?.place == .new(category: .login))

		let again = try #require(await EntryModel.reopened(core: core, accountId: "lena", messages: Messages(), writable: ["privat"]))
		#expect(again.isNew && again.isChanged && again.draft.written == model.draft.written)
		await again.close()
		#expect(await EntryModel.reopened(core: core, accountId: "lena", messages: Messages(), writable: ["privat"]) == nil)
	}

	/// The keyboard has a window of its own, and nobody sees a touch there.
	@Test func whoeverOnlyTypesIsThereAsWell() async {
		let core = KeepingCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat"))
		await model.keep()
		#expect(await core.uses == 0)
		for title in ["Shop", "Shop in town"] {
			model.write(.title, title)
			await model.keep()
		}
		#expect(await core.uses == 2)
	}

	@Test(.timeLimit(.minutes(1))) func aFormThatIsClosedWhileCoreKeepsItIsGone() async {
		let core = KeepingCore(isSlow: true)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat"))
		model.write(.title, "Shop")
		// The page has this task, and it ends with the page.
		let keeping = Task { await model.keep() }
		while await !core.isAsked, !Task.isCancelled { await Task.yield() }
		keeping.cancel()
		await model.close()
		await keeping.value
		#expect(await core.draft == nil)
	}

	/// Its files may still wait for another try, and a Lock must not bring the form back as if nothing were saved.
	@Test func whatIsSavedIsNoDraftAnyMore() async {
		let core = KeepingCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat"))
		model.write(.title, "Shop")
		await model.keep()
		#expect(await model.save() == "shop")
		#expect(await core.draft == nil)
	}

	/// The Lock ends the file, and the change of the text would have come after it.
	@Test(.timeLimit(.minutes(1))) func whatSomebodyWroteIsKeptWhileItsFilesAreOnTheirWay() async throws {
		let item = shop(data: .login(data: PublicLoginItemData(title: "Shop")), hasTotp: false)
		let core = KeepingCore(item: item)
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: item)
		model.write(.title, "Shop two")
		let url = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).txt")
		try Data("large".utf8).write(to: url)
		defer { try? FileManager.default.removeItem(at: url) }
		let chosen = try #require(ChosenFile(url))
		model.change { $0.files.append(EntryFile(id: "new", name: chosen.name, size: chosen.size, chosen: chosen)) }
		await core.hold(file: true)
		let saving = Task { await model.save() }
		while !model.isSaving { await Task.yield() }
		await model.keep()
		#expect(await core.uses == 0, "nobody has typed anything")
		await core.hold()
		#expect(await saving.value == nil)

		let again = try #require(await EntryModel.reopened(core: core, accountId: "lena", messages: Messages(), writable: ["privat"]))
		#expect(again.draft[.title] == "Shop two" && again.missing == [chosen.name])
	}

	@Test(.timeLimit(.minutes(1)), arguments: [true, false]) func whoeverLeavesWhileCoreTakesTheChangeFindsNoDraftOfIt(isNew: Bool) async {
		let item = shop(data: .login(data: PublicLoginItemData(title: "Shop")), hasTotp: false)
		let core = KeepingCore(item: item)
		let model = isNew
			? EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat"))
			: EntryModel(core: core, accountId: "lena", messages: Messages(), editing: item)
		model.write(.title, "Shop two")
		await core.hold(answer: true)
		let saving = Task { await model.save() }
		while await !core.isTaking { await Task.yield() }
		let leaving = Task { await model.keep() }
		try? await Task.sleep(for: .milliseconds(50))
		await core.hold()
		await leaving.value
		#expect(await saving.value == "shop")
		await model.keep()
		#expect(await core.draft == nil)
	}

	/// `Life` tells Core that somebody has left as soon as this has ended, and then nothing can drop it any more.
	@Test(.timeLimit(.minutes(1))) func whoeverLeavesRightAfterSavingWaitsUntilTheDraftIsGone() async {
		let core = KeepingCore()
		let model = EntryModel(core: core, accountId: "lena", messages: Messages(), draft: EntryDraft(category: .login, vaultId: "privat"))
		model.write(.title, "Shop")
		await model.keep()
		await core.hold(drop: true)
		let saving = Task { await model.save() }
		while await !core.isDropping { await Task.yield() }
		var hasLeft = false
		let leaving = Task {
			await model.keep()
			hasLeft = true
		}
		try? await Task.sleep(for: .milliseconds(50))
		#expect(!hasLeft)
		await core.hold()
		await leaving.value
		#expect(await core.draft == nil)
		#expect(await saving.value == "shop")
	}

	/// Whatever happened to the Item meanwhile, the form belongs to the version that somebody saw.
	@Test func anEditThatWasKeptBelongsToTheItemAsItWas() async throws {
		var item = shop(data: .login(data: PublicLoginItemData(title: "Shop")), hasTotp: false)
		let asShown = try #require(item.editGuard)
		let seen = item
		item.editGuard?.contentId = "newer"
		let core = KeepingCore(item: item)
		let kept = EntryModel(core: core, accountId: "lena", messages: Messages(), editing: seen)
		kept.write(.title, "Shop two")
		await kept.keep()
		let again = try #require(await EntryModel.reopened(core: core, accountId: "lena", messages: Messages(), writable: ["privat"]))
		#expect(!again.isNew && again.draft[.title] == "Shop two")
		#expect(await again.save() == "shop")
		guard case .updateItem(_, _, asShown, _, _, _)? = await core.saved.first else { return #expect(Bool(false)) }
	}
}
