import Foundation
import Synchronization
import Testing
import UIKit
@testable import Bittery

@MainActor
struct AutoFillTests {
	/// One Account with a Login for the shop. It gives nothing before it is open.
	private actor FillCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private(set) var shutdowns = 0
		private let needsPerson: Bool
		private let isKnown: Bool
		/// It was locked after the list had come.
		private let isClosed: Bool

		init(needsPerson: Bool = false, isKnown: Bool = true, isClosed: Bool = false) {
			(self.needsPerson, self.isKnown, self.isClosed) = (needsPerson, isKnown, isClosed)
		}

		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			requests.append(request)
			return switch request {
			case .findLogins(let address) where address.contains("nas.home"):
				.succeeded(.loginsFound(logins: LoginsForPage(isPortOpen: true, logins: [], sameHost: ["a", "b"].map(Self.atHome))))
			case .findLogins(let address) where address.hasPrefix("http://shop"):
				.succeeded(.loginsFound(logins: LoginsForPage(logins: [Self.saved(isReadable: true)])))
			case .findLogins(let address) where address.contains("sh0p"):
				.succeeded(.loginsFound(logins: LoginsForPage(logins: [], similar: SimilarLogin(isSuspicious: true, login: Self.login))))
			case .readLoginSuggestions: .succeeded(.loginSuggestions(suggestions: [.password(itemId: "shop", userName: "lena", website: "shop.example")]))
			case .findLogins(let address): .succeeded(.loginsFound(logins: LoginsForPage(logins: address.contains("shop.example") ? [Self.login] : [])))
			case .fillIn where isClosed: .failed(RuntimeError(code: .accountLocked, message: ""))
			case .fillIn(let account, _, _, let item, _, let wanted):
				if let password = Self.passwords["\(account)/\(item)"] {
					.succeeded(
						.filledIn(
							hasMore: false,
							values: wanted.map { FilledValue(text: $0 == .password ? password : $0 == .oneTimeCode ? "123456" : "lena", value: $0) }))
				} else {
					.failed(RuntimeError(code: .authorityMissing, message: ""))
				}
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
								ItemHit(item: ListedItem(category: .login, favorite: false, itemId: "bank", status: .authoritative, steps: [.username, .password], title: "Bank", vaultId: "v", website: "bank.example")),
								ItemHit(item: ListedItem(category: .authenticator, favorite: false, itemId: "codes", status: .authoritative, steps: [.code], title: "Bank codes", vaultId: "v")),
								ItemHit(item: ListedItem(category: .secureNote, favorite: false, itemId: "note", status: .authoritative, steps: [], title: "Bank note", vaultId: "v")),
							], hereCount: 2, isPlaceMeant: false, marked: "bank", near: [], tags: [], vaults: [])))
			case .setLoginAddress(_, _, _, let item): .succeeded(.accepted(itemId: item, operationId: "1", replicaRevision: "1"))
			case .setBiometricEnabled(let account, let isOn): .succeeded(.biometricEnabled(accountId: account, enabled: isOn))
			default: .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { self.request(request) }
		func shutdown() { shutdowns += 1 }

		nonisolated func observe(_ asked: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			if case .itemPlaces = asked {
				let members = ["lena", "nora"].map { name in
					VaultMemberProjection(email: "\(name)@brandt.example", isYou: name == "lena", name: name, role: .member, userId: name)
				}
				let vault = VaultProjection(color: .blue, keyRotationDue: false, members: members, name: "Private", role: .owner, vaultId: "v", vaultType: .team)
				let places = ItemPlacesProjection(accountId: "a", itemCount: 2, nextVaultColor: .blue, recentVaultIds: [], tags: [], vaults: [vault])
				return AsyncThrowingStream { $0.yield(.itemPlaces(places)) }
			}
			let accounts = isKnown ? [AutoFillTests.lena] : []
			return AsyncThrowingStream { $0.yield(.runtimeStatus(RuntimeStatusProjection(accountId: nil, accounts: accounts, closed: false, revision: "1"))) }
		}

		/// Under the Account and the Item, as Core finds them.
		private static let passwords = ["a/shop": "secret", "a/bank": "secret", "a/codes": "", "a/photos": "of a", "b/photos": "of b"]

		/// The same shared Login in two Accounts.
		private static func atHome(_ accountId: String) -> LoginForPage {
			LoginForPage(
				accountId: accountId, address: "http://nas.home:5000", canAddAddress: true, isExact: false, itemId: "photos", losesEncryption: false,
				otherPeople: 0, title: "Photos", userName: "lena", vaultId: "v", vaultName: "Private")
		}

		private static let login = saved(isReadable: false)

		private static func saved(isReadable: Bool) -> LoginForPage {
			LoginForPage(
				accountId: "a", address: "https://www.shop.example", canAddAddress: true, isExact: true, itemId: "shop", losesEncryption: isReadable,
				otherPeople: 0, title: "Shop", userName: "lena", vaultId: "v", vaultName: "Private")
		}
	}

	private nonisolated static var lena: AccountStatus {
		var account = AccountStatus.lena
		(account.accountId, account.access) = ("a", .locked)
		return account
	}

	private final class Given { var answers: [Answer] = [] }

	private func opened(_ asked: Asked, _ core: FillCore = FillCore(), suggested: Suggested? = nil, patience: Duration = .zero, _ given: Given = Given()) async -> AutoFillModel {
		let model = AutoFillModel(core: core, asked: asked, suggested: suggested, patience: patience, activeId: nil) { given.answers.append($0) }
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
		#expect(
			await core.requests.last
				== .fillIn(accountId: "a", address: "https://other.example", isForeign: true, itemId: "bank", place: nil, wanted: [.userName, .password]))
		// Whether the address comes to the Login is a question of its own, and it names the others who get it, too.
		#expect(given.answers.isEmpty && model.joining?.otherPeople == 1 && model.joining?.vaultName == "Private")
		await model.join(true)
		#expect(await core.requests.last == .setLoginAddress(accountId: "a", address: "https://other.example", belongs: true, itemId: "bank"))
		#expect(given.answers == [.password(userName: "lena", password: "secret")])
	}

	@Test func whatOthersCouldReadNeedsAYesInTheList() async throws {
		let given = Given()
		let model = await opened(.password(websites: ["http://shop.example"]), FillCore(), given)
		await model.pick(try #require(model.offers.first))
		#expect(given.answers.isEmpty && model.readable?.itemId == "shop" && model.isPageReadable)
		await model.chooseReadable()
		#expect(given.answers.count == 1 && model.readable == nil)
	}

	/// Above the keyboard iOS names the domain alone, also of a page without encryption. So nobody can be asked there.
	@Test func aLoginThatWasChosenAboveTheKeyboardIsFilledInAtOnce() async {
		let given = Given()
		let model = await opened(.password(websites: ["https://shop.example"]), FillCore(), suggested: Suggested(record: "a/shop"), given)
		#expect(given.answers == [.password(userName: "lena", password: "secret")])
		#expect(model.readable == nil && !model.isPageReadable)
	}

	@Test func aPageThatMayBeAFakeIsNamed() async {
		let model = await opened(.password(websites: ["https://sh0p.example"]))
		#expect(model.offers.isEmpty && model.similar?.isSuspicious == true)
		#expect(difference(of: "sh0p.example", to: "shop.example") == ("sh", "0", "p.example"))
		#expect(difference(of: "shop.example", to: "shop.example") == ("shop.example", "", ""))
	}

	@Test func theExtensionTakesAwayWhatHasGone() async {
		let shelf = Shelf([Self.one("a/gone"), Self.one("b/signed-out")])
		let model = AutoFillModel(
			core: FillCore(), asked: .password(websites: []), suggestions: await Self.suggestions(shelf), activeId: nil) { _ in }
		await model.open()
		await model.finish()
		#expect(await shelf.shown == [Self.one("a/gone")])
		await model.opened(Self.lena)
		await model.finish()
		#expect(await shelf.shown.map(\.record) == ["a/shop"])
	}

	@Test func aServiceAtHomeIsAskedAboutAndItsAddressIsNeverKept() async {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.password(websites: ["http://nas.home"]), core, given)
		#expect(model.offers.count == 2 && Set(model.offers.map(\.id)).count == 2)
		#expect(model.offers.allSatisfy { $0.isUncertain && $0.savedFor == "nas.home:5000" })
		// The one of the second Account, although the Item is the same.
		let second = model.offers.last
		#expect(second?.accountId == "b" && second?.itemId == model.offers.first?.itemId)
		model.foreign = second
		await model.chooseForeign()
		#expect(
			await core.requests.last
				== .fillIn(accountId: "b", address: "http://nas.home", isForeign: true, itemId: "photos", place: nil, wanted: [.userName, .password]))
		#expect(model.joining == nil && given.answers == [.password(userName: "lena", password: "of b")])
	}

	@Test func aCodeCanComeFromAnItemOfItsOwn() async {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.code(websites: ["https://other.example"]), core, given)
		model.query = "bank"
		await model.search()
		#expect(model.found.map(\.itemId) == ["codes"] && model.found.first?.category == .authenticator)
		model.foreign = model.found.first
		await model.chooseForeign()
		#expect(given.answers == [.code("123456")] && model.joining == nil)
	}

	/// The second of two quick taps lands on the question that has just come.
	@Test func aSecondTapIsNoYes() async {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.password(websites: ["https://other.example"]), core, patience: .milliseconds(300), given)
		model.query = "bank"
		await model.search()
		model.foreign = model.found.first
		await model.chooseForeign()
		#expect(model.joining == nil && model.foreign != nil)
		try? await Task.sleep(for: .milliseconds(350))
		await model.chooseForeign()
		await model.join(true)
		#expect(model.joining != nil && given.answers.isEmpty)
		#expect(await !core.requests.contains { if case .setLoginAddress = $0 { true } else { false } })
	}

	/// The Vaults of this Core stay at home as soon as somebody asks which there are.
	private actor LeavingCore: CoreClient {
		private var hasLeft = false
		func leave() { hasLeft = true }
		func request(_ request: RuntimeRequest) -> RuntimeOutcome {
			if case .readLoginSuggestions = request {
				return .succeeded(.loginSuggestions(suggestions: hasLeft ? [] : [.password(itemId: "shop", userName: "", website: "shop.example")]))
			}
			guard case .findLogins = request else { return .failed(RuntimeError(code: .invariantViolation, message: "")) }
			let login = LoginForPage(
				accountId: "a", address: "http://shop.example", canAddAddress: true, isExact: true, itemId: "shop", losesEncryption: true, otherPeople: 0,
				title: "Shop", userName: "lena", vaultId: "v", vaultName: "Private")
			return .succeeded(.loginsFound(logins: LoginsForPage(logins: hasLeft ? [] : [login])))
		}
		nonisolated func observe(_ asked: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			let places = ItemPlacesProjection(accountId: "a", itemCount: 0, nextVaultColor: .blue, recentVaultIds: [], tags: [], vaults: [])
			return AsyncThrowingStream { stream in
				Task {
					if case .itemPlaces = asked {
						await leave()
						stream.yield(.itemPlaces(places))
					}
					stream.finish()
				}
			}
		}
	}

	@Test func aVaultThatStaysAtHomeLeavesTheOpenList() async throws {
		let shelf = Shelf()
		let model = AutoFillModel(
			core: LeavingCore(), asked: .password(websites: ["http://shop.example"]), suggestions: await Self.suggestions(shelf), activeId: nil
		) { _ in }
		await model.opened(Self.lena)
		await model.finish()
		#expect(await shelf.shown == [Self.one("a/shop")])
		await model.pick(try #require(model.offers.first))
		#expect(model.readable != nil)
		await model.followVaults()
		#expect(model.offers.isEmpty && model.readable == nil && model.openId == "a")
		await model.finish()
		#expect(await shelf.shown.isEmpty)
	}

	@Test func whatClosedMeanwhileIsUnlockedAgain() async throws {
		let given = Given()
		let model = await opened(.password(websites: ["https://shop.example"]), FillCore(isClosed: true), given)
		await model.choose(try #require(model.offers.first))
		#expect(model.stage == .locked(Self.lena) && model.offers.isEmpty && given.answers.isEmpty && model.problem == nil)
	}

	@Test func aNoKeepsNothingAndStillFillsIn() async {
		let (core, given) = (FillCore(), Given())
		let model = await opened(.password(websites: ["https://other.example"]), core, given)
		model.query = "bank"
		await model.search()
		model.foreign = model.found.first
		await model.chooseForeign()
		let asked = await core.requests.count
		await model.join(false)
		#expect(await core.requests.count == asked)
		#expect(given.answers.count == 1)
	}

	@Test func anAppWithoutAWebsiteIsNeverAskedAbout() async {
		let given = Given()
		let model = await opened(.password(websites: []), FillCore(), given)
		model.query = "bank"
		await model.search()
		model.foreign = model.found.first
		await model.chooseForeign()
		#expect(model.joining == nil && given.answers.count == 1)
	}

	@Test func aFaceForTheNextTimeIsTurnedOnOnlyAfterTheUnlock() async {
		let core = FillCore()
		let model = AutoFillModel(core: core, asked: .password(websites: ["https://shop.example"]), activeId: nil) { _ in }
		await model.open()
		model.wantsBiometrics = true
		#expect(await core.requests.isEmpty)
		await model.opened(Self.lena)
		#expect(await core.requests.first == .setBiometricEnabled(accountId: "a", enabled: true))
		#expect(model.offers.count == 1)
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

	@Test func aPictureThatWouldFillTheMemoryIsNotDrawn() throws {
		func png(_ side: Int) throws -> Data {
			let grey = CGColorSpaceCreateDeviceGray()
			let context = try #require(CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0, space: grey, bitmapInfo: 0))
			let image = try #require(context.makeImage())
			return try #require(UIImage(cgImage: image).pngData())
		}
		#expect(smallImage(try png(4000)) == nil)
		#expect(smallImage(try png(1000))?.size == CGSize(width: 256, height: 256))
		#expect(smallImage(try png(32))?.size == CGSize(width: 32, height: 32))
		#expect(smallImage(Data([1, 2, 3])) == nil)
	}

	private final class Memory: SuggestionMemory {
		private let given: Mutex<SuggestedBefore>
		init(_ given: SuggestedBefore = SuggestedBefore()) { self.given = Mutex(given) }
		func read() -> SuggestedBefore { given.withLock { $0 } }
		func write(_ new: SuggestedBefore) { given.withLock { $0 = new } }
	}

	/// iOS with what it has got, and Bittery knows of it.
	private static func suggestions(_ shelf: Shelf, pause: Duration = .milliseconds(200), isWanted: Bool = true) async -> Suggestions {
		Suggestions(store: shelf, memory: Memory(SuggestedBefore(suggestions: await shelf.shown)), pause: pause) { isWanted }
	}

	private actor Shelf: SuggestionStore {
		private struct Busy: Error {}
		private(set) var shown: Set<Suggestion>
		private var refusals: Int
		private let isSlow: Bool
		init(_ shown: Set<Suggestion> = [], refusals: Int = 0, isSlow: Bool = false) {
			(self.shown, self.refusals, self.isSlow) = (shown, refusals, isSlow)
		}
		private var isTurnedOn = true
		func isOn() -> Bool { isTurnedOn }
		func turnOff() { (isTurnedOn, shown) = (false, []) }
		func turnOn() { isTurnedOn = true }
		func replace(with suggestions: Set<Suggestion>) async throws {
			if isSlow { try? await Task.sleep(for: .milliseconds(2)) }
			if refusals > 0 { refusals -= 1; throw Busy() }
			shown = suggestions
		}
	}

	private actor SuggestingCore: CoreClient {
		static let locked = RuntimeOutcome.failed(RuntimeError(code: .accountLocked, message: ""))
		private let answer: RuntimeOutcome
		private let isTravelling: Bool
		init(_ answer: RuntimeOutcome, isTravelling: Bool = false) { (self.answer, self.isTravelling) = (answer, isTravelling) }
		func request(_ request: RuntimeRequest) -> RuntimeOutcome { request == .readLoginSuggestions(accountId: "a") ? answer : Self.locked }
		func request(_ request: RuntimeRequest, file _: Int32) -> RuntimeOutcome { self.request(request) }
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.yield(.travelMode(TravelModeProjection(accountId: "a", isOn: isTravelling, revision: "1"))); $0.finish() }
		}
	}

	@Test func iosGetsWhatCoreNamesAndKeepsItWhenCoreIsLocked() async {
		let shelf = Shelf()
		let suggestions = await Self.suggestions(shelf)
		let named: [LoginSuggestion] = [
			.password(itemId: "shop", userName: "lena", website: "shop.example"), .oneTimeCode(itemId: "shop", userName: "lena", website: "shop.example"),
			.passkey(credentialId: "AQ", itemId: "shop", rpId: "shop.example", userHandle: "BA", userName: "lena"),
			.passkey(credentialId: "?", itemId: "odd", rpId: "shop.example", userHandle: "BA", userName: "lena"),
		]
		await suggestions.follow("a", SuggestingCore(.succeeded(.loginSuggestions(suggestions: named))))
		let kinds: [Suggestion.Kind] = [.password, .code, .passkey(credentialId: Data([1]), userHandle: Data([4]))]
		let expected = Set(kinds.map { Suggestion(kind: $0, website: "shop.example", userName: "lena", record: "a/shop") })
		#expect(await shelf.shown == expected)
		await suggestions.follow("a", SuggestingCore(SuggestingCore.locked))
		#expect(await shelf.shown == expected)
	}

	private static func one(_ record: String, _ website: String = "shop.example") -> Suggestion {
		Suggestion(kind: .password, website: website, userName: "", record: record)
	}

	private static func naming(_ items: String..., isTravelling: Bool = false) -> SuggestingCore {
		SuggestingCore(.succeeded(.loginSuggestions(suggestions: items.map { .password(itemId: $0, userName: "", website: "shop.example") })), isTravelling: isTravelling)
	}

	@Test func eachAccountKeepsItsOwnSuggestionsAndTakesThemAlong() async {
		let shelf = Shelf([Self.one("a/gone"), Self.one("a/stays"), Self.one("b/other")])
		let suggestions = await Self.suggestions(shelf)
		await suggestions.follow("a", Self.naming("stays", "new"))
		#expect(await shelf.shown == [Self.one("a/stays"), Self.one("a/new"), Self.one("b/other")])
		await suggestions.forget(allBut: ["b"])
		#expect(await shelf.shown == [Self.one("b/other")])
		// Somebody has said no.
		await Self.suggestions(shelf, isWanted: false).follow("a", Self.naming("new"))
		#expect(await shelf.shown.isEmpty)
	}

	/// Answers only when the test says so.
	private actor WaitingCore: CoreClient {
		private var waiting: CheckedContinuation<Void, Never>?
		var isAsked: Bool { waiting != nil }
		func answer() { waiting?.resume() }
		func request(_: RuntimeRequest) async -> RuntimeOutcome {
			await withCheckedContinuation { waiting = $0 }
			return .succeeded(.loginSuggestions(suggestions: [.password(itemId: "shop", userName: "", website: "shop.example")]))
		}
		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { .init { $0.finish() } }
	}

	@Test(.timeLimit(.minutes(1))) func whatWasToldLastCountsHoweverSlowIosIs() async {
		let (shelf, core) = (Shelf(isSlow: true), WaitingCore())
		let suggestions = await Self.suggestions(shelf)
		let first = Task { await suggestions.follow("a", core) }
		while await !core.isAsked, !Task.isCancelled { await Task.yield() }
		// Somebody signs out while the list is still on its way.
		let second = Task { await suggestions.empty() }
		try? await Task.sleep(for: .milliseconds(20))
		await core.answer()
		await first.value
		await second.value
		#expect(await shelf.shown.isEmpty)
	}

	/// Somebody has turned Bittery off in iOS and on again. The same list goes there once more.
	@Test func iosGetsThemAgainAfterItHasForgotten() async {
		let shelf = Shelf()
		let suggestions = await Self.suggestions(shelf)
		await suggestions.follow("a", Self.naming("shop"))
		await shelf.turnOff()
		await suggestions.follow("a", Self.naming("shop"))
		await shelf.turnOn()
		await suggestions.follow("a", Self.naming("shop"))
		#expect(await shelf.shown == [Self.one("a/shop")])
	}

	@Test func whatIosHasGotIsKeptSealed() throws {
		let keys = AppleDeviceKeys(owner: "test.\(UUID())")
		defer { try? keys.forgetEverything() }
		let file = URL.temporaryDirectory.appending(path: "suggestions-\(UUID())")
		let memory = SealedSuggestions(keys: keys, file: file)
		#expect(memory.read() == SuggestedBefore())
		let given = SuggestedBefore(
			suggestions: [Self.one("a/shop"), Suggestion(kind: .passkey(credentialId: Data([1]), userHandle: Data([4])), website: "shop.example", userName: "lena", record: "a/shop")],
			travelling: ["a"])
		memory.write(given)
		#expect(memory.read() == given)
		#expect(try Data(contentsOf: file).range(of: Data("shop.example".utf8)) == nil)
		memory.write(SuggestedBefore())
		#expect(!FileManager.default.fileExists(atPath: file.path))
	}

	@Test func aBusyIosIsAskedAgain() async {
		let shelf = Shelf([Self.one("a/shop")], refusals: 3)
		await Self.suggestions(shelf, pause: .zero).forget(allBut: [])
		#expect(await shelf.shown.isEmpty)
	}

	@Test func aJourneyThatBeginsWhileTheAccountIsLockedTakesItsSuggestions() async {
		let shelf = Shelf([Self.one("a/home"), Self.one("b/other")])
		let suggestions = await Self.suggestions(shelf)
		await suggestions.noteTravelWhileLocked("a")
		#expect(await shelf.shown == [Self.one("b/other")])
		// After the next unlock only what travels is there, and a Lock leaves it.
		await suggestions.follow("a", Self.naming("bag", isTravelling: true))
		await suggestions.noteTravelWhileLocked("a")
		#expect(await shelf.shown == [Self.one("a/bag"), Self.one("b/other")])
	}
}
