import Foundation
import Testing
@testable import Bittery

@MainActor
struct AutoFillTests {
	/// One Account with a Login for the shop. It gives nothing before it is open.
	private actor FillCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private(set) var shutdowns = 0
		private let needsPerson: Bool
		private let isKnown: Bool

		init(needsPerson: Bool = false, isKnown: Bool = true) { (self.needsPerson, self.isKnown) = (needsPerson, isKnown) }

		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			requests.append(request)
			return switch request {
			case .findLogins(let address): .succeeded(.loginsFound(logins: LoginsForPage(logins: address.contains("shop.example") ? [Self.login] : [])))
			case .fillIn(_, _, _, _, _, let wanted):
				.succeeded(
					.filledIn(
						hasMore: false,
						values: wanted.map { FilledValue(text: $0 == .password ? "secret" : $0 == .oneTimeCode ? "123456" : "lena", value: $0) }))
			case .findPhonePasskeys:
				.succeeded(
					.passkeyChoices(choices: [PasskeyChoice(accountId: "a", credentialId: "AQ", itemId: "shop", title: "Shop", userName: "lena", vaultId: "v", vaultName: "Private")]))
			case .findPhonePasskeyPlaces:
				.succeeded(.passkeyChoices(choices: [PasskeyChoice(accountId: "a", title: "shop.example", userName: "lena", vaultId: "v", vaultName: "Private")]))
			case .usePhonePasskey:
				needsPerson
					? .succeeded(.personRequired)
					: .succeeded(.passkeyUsed(assertion: PasskeyAssertion(authenticatorData: "Ag", clientDataJson: "", credentialId: "AQ", signature: "Aw", userHandle: "BA")))
			case .createPhonePasskey: .succeeded(.passkeyExists)
			case .searchItems:
				.succeeded(
					.itemsFound(
						found: ItemSearchResult(
							deleted: [], elsewhere: [], elsewhereCount: 0,
							here: [
								ItemHit(item: ListedItem(category: .login, favorite: false, itemId: "bank", status: .authoritative, steps: [], title: "Bank", vaultId: "v", website: "bank.example")),
								ItemHit(item: ListedItem(category: .secureNote, favorite: false, itemId: "note", status: .authoritative, steps: [], title: "Bank note", vaultId: "v")),
							], hereCount: 2, isPlaceMeant: false, marked: "bank", near: [], tags: [], vaults: [])))
			default: .succeeded(.languageSet)
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { self.request(request) }
		func shutdown() { shutdowns += 1 }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			let accounts = isKnown ? [AutoFillTests.lena] : []
			return AsyncThrowingStream { $0.yield(.runtimeStatus(RuntimeStatusProjection(accountId: nil, accounts: accounts, closed: false, revision: "1"))) }
		}

		private static let login = LoginForPage(
			accountId: "a", address: "https://www.shop.example", canAddAddress: true, isExact: true, itemId: "shop", losesEncryption: false, otherPeople: 0,
			title: "Shop", userName: "lena", vaultId: "v", vaultName: "Private")
	}

	private nonisolated static var lena: AccountStatus {
		var account = AccountStatus.lena
		(account.accountId, account.access) = ("a", .locked)
		return account
	}

	private final class Given { var answers: [Answer] = [] }

	private func opened(_ asked: Asked, _ core: FillCore = FillCore(), suggested: Suggested? = nil, _ given: Given = Given()) async -> AutoFillModel {
		let model = AutoFillModel(core: core, asked: asked, suggested: suggested, activeId: nil) { given.answers.append($0) }
		await model.open()
		await model.opened(Self.lena)
		return model
	}

	private let passkey = PasskeyAsked(rpId: "shop.example", clientDataHash: Data([7]), allowed: [], needsPerson: true)

	@Test func nothingIsAskedForBeforeSomebodyHasUnlocked() async {
		let core = FillCore()
		let model = AutoFillModel(core: core, asked: .password(websites: ["https://shop.example"]), activeId: nil) { _ in }
		await model.open()
		#expect(model.stage == .locked(Self.lena))
		#expect(await core.requests.isEmpty && model.offers.isEmpty)

		let nobody = AutoFillModel(core: FillCore(isKnown: false), asked: .password(websites: []), activeId: nil) { _ in }
		await nobody.open()
		#expect(nobody.stage == .nobody)
	}

	@Test func theChosenLoginIsTheAnswer() async throws {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.password(websites: ["https://shop.example/login"]), core, given)
		await model.choose(try #require(model.offers.first))
		#expect(given.answers == [.password(userName: "lena", password: "secret")])
		#expect(
			await core.requests.last
				== .fillIn(accountId: "a", address: "https://shop.example/login", isForeign: false, itemId: "shop", place: nil, wanted: [.userName, .password]))
	}

	@Test func aSuggestionIsAnsweredAfterTheUnlockAndOnlyIfItStillFits() async {
		let given = Given()
		_ = await opened(.code(websites: ["https://shop.example"]), suggested: Suggested(record: "a/shop"), given)
		#expect(given.answers == [.code("123456")])
		let gone = Given()
		let model = await opened(.code(websites: ["https://shop.example"]), suggested: Suggested(record: "a/gone"), gone)
		#expect(gone.answers.isEmpty && model.offers.count == 1 && model.query.isEmpty)
		// A machine at home, whose port iOS does not name.
		let home = await opened(.password(websites: ["https://nas.home"]), suggested: Suggested(record: "a/nas"), gone)
		#expect(gone.answers.isEmpty && home.query == "nas.home")
	}

	@Test func aLoginThatDoesNotBelongThereNeedsASecondYes() async {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.password(websites: ["https://other.example"]), core, given)
		model.query = "bank"
		await model.search()
		#expect(model.found.map(\.title) == ["Bank"])
		model.foreign = model.found.first
		#expect(given.answers.isEmpty)
		await model.chooseForeign()
		#expect(given.answers.count == 1)
		#expect(
			await core.requests.last
				== .fillIn(accountId: "a", address: "https://other.example", isForeign: true, itemId: "bank", place: nil, wanted: [.userName, .password]))
	}

	@Test func aPasskeySignsWhatIosHasHanded() async throws {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.passkey(passkey, websites: []), core, given)
		await model.choose(try #require(model.offers.first))
		#expect(
			given.answers == [
				.signedIn(PasskeyAnswer(credentialId: Data([1]), userHandle: Data([4]), authenticatorData: Data([2]), signature: Data([3])))
			])
		guard case .usePhonePasskey("a", let use)? = await core.requests.last else { return #expect(Bool(false)) }
		#expect(use.clientDataHash == "Bw" && use.rpId == "shop.example" && use.needsPerson && use.caller == .system)
	}

	/// Core says whether the person was here. A new Core begins locked, so somebody proves it again.
	@Test func whenTheUnlockIsTooLongAgoSomebodyUnlocksAgain() async throws {
		let (core, given) = (FillCore(needsPerson: true), Given())
		let model = await opened(.passkey(passkey, websites: []), core, given)
		await model.choose(try #require(model.offers.first))
		#expect(given.answers.isEmpty && model.asksAgain)
		#expect(model.stage == .locked(Self.lena))
		#expect(await core.shutdowns == 1)
	}

	@Test func aNewPasskeyThatIsHereAlreadyHasAnAnswerOfItsOwn() async throws {
		let given = Given()
		let asked = NewPasskeyAsked(rpId: "shop.example", clientDataHash: Data([7]), userName: "lena", userId: Data([1]), excluded: [Data([1])], needsPerson: false)
		let model = await opened(.newPasskey(asked), FillCore(), given)
		await model.choose(try #require(model.offers.first))
		#expect(given.answers == [.exists])
	}

	@Test(arguments: [Data(), Data([255, 254, 253]), Data([1]), Data([1, 2]), Data(repeating: 251, count: 32)])
	func bytesSurviveTheTextOfTheWeb(bytes: Data) {
		#expect(Data(base64url: bytes.base64url) == bytes)
		#expect(!bytes.base64url.contains { "+/=".contains($0) })
	}

	private actor Shelf: SuggestionStore {
		private(set) var shown: Set<Suggestion>
		init(_ shown: Set<Suggestion> = []) { self.shown = shown }
		func isOn() -> Bool { true }
		func known() -> Set<Suggestion> { shown }
		func add(_ suggestions: Set<Suggestion>) { shown.formUnion(suggestions) }
		func remove(_ suggestions: Set<Suggestion>) { shown.subtract(suggestions) }
		func empty() { shown = [] }
	}

	private func item(_ id: String, _ website: String?, _ steps: [ItemStep], category: ItemCategory = .login) -> ListedItem {
		ListedItem(category: category, detail: .text("lena"), favorite: false, itemId: id, status: .authoritative, steps: steps, title: "Secret title", vaultId: "v", website: website)
	}

	@Test func iosLearnsWebsitesAndUserNamesAndNothingElse() {
		let items = [
			item("shop", "shop.example", [.username, .password, .code]), item("home", nil, [.password]), item("card", "bank.example", [.number], category: .creditCard),
		]
		#expect(
			Suggestion.of(items, accountId: "a") == [
				Suggestion(kind: .password, website: "shop.example", userName: "lena", record: "a/shop"),
				Suggestion(kind: .code, website: "shop.example", userName: "lena", record: "a/shop"),
			])
	}

	@Test func eachAccountKeepsItsOwnSuggestionsAndTakesThemAlong() async {
		func one(_ record: String, _ website: String = "shop.example") -> Suggestion { Suggestion(kind: .password, website: website, userName: "", record: record) }
		let shelf = Shelf([one("a/gone"), one("a/stays"), one("b/other")])
		let suggestions = Suggestions(store: shelf) { true }
		await suggestions.show([one("a/stays"), one("a/new")], of: "a")
		#expect(await shelf.shown == [one("a/stays"), one("a/new"), one("b/other")])
		await suggestions.forget(allBut: ["b"])
		#expect(await shelf.shown == [one("b/other")])
		// Somebody has said no.
		await Suggestions(store: shelf) { false }.show([one("b/other")], of: "b")
		#expect(await shelf.shown.isEmpty)
	}
}
