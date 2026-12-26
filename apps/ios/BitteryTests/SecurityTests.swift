import Foundation
import Testing
@testable import Bittery

@MainActor
struct SecurityTests {
	private actor SecurityCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private var made = 0
		/// Like Core: an Item waits until it has another password.
		private var noted: [MadePassword] = []
		private let (reports, sender) = AsyncThrowingStream.makeStream(of: RuntimeProjection?.self)

		nonisolated func send(_ report: PasswordReportProjection?) { sender.yield(report.map(RuntimeProjection.passwordReport)) }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			requests.append(request)
			switch request {
			case .makePassword(let recipe):
				made += 1
				return .succeeded(.passwordMade(made: NewPassword(password: "new-\(made)", recipe: recipe, strength: .strong)))
			case .setLoginPassword(_, let id, _):
				for index in noted.indices where noted[index].waitsFor == id { noted[index].waitsFor = nil }
				return .succeeded(.accepted(itemId: id, operationId: "1", replicaRevision: "1"))
			case .noteMadePassword(_, _, let password, let itemId):
				noted.removeAll { $0.password == password }
				noted.insert(MadePassword(password: password, usedAt: "2026-12-25T00:00:00Z", waitsFor: itemId), at: 0)
				return .succeeded(.noted)
			case .readMadePasswords: return .succeeded(.madePasswords(passwords: noted))
			case .setLeakCheck, .notePasswordHandled: return .succeeded(.noted)
			default: return .failed(RuntimeError(code: .invariantViolation, message: ""))
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { await self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { reports }
	}

	private func reported(_ id: String, sameAs: String? = nil, protects: Protects? = nil, since: String = "2024-01-01T00:00:00Z") -> ReportedPassword {
		ReportedPassword(
			item: ListedItem(category: .login, favorite: false, itemId: id, status: .authoritative, steps: [], title: id, vaultId: "privat"),
			length: 6, protects: protects, sameAs: sameAs, since: since)
	}

	private func report(
		_ passwords: [ReportedPassword], isRated: Bool = true, isAlsoWeak: Bool = false, leaks: LeakProgress = LeakProgress(isOn: false, unchecked: 0)
	) -> PasswordReportProjection {
		PasswordReportProjection(
			accountId: "lena", formerMembers: [], groups: [PasswordGroup(isAlsoWeak: isAlsoWeak, passwords: passwords, problem: .reused)],
			isRated: isRated, leaks: leaks, seen: [], toChange: 1, total: 2)
	}

	private var shop: ItemProjection {
		ItemProjection(
			accountId: "lena", changedBy: .you, createdAt: "", data: .login(data: PublicLoginItemData(password: "old", title: "Shop")),
			favorite: false, itemId: "shop", status: .authoritative, updatedAt: "", vaultId: "privat")
	}

	/// Runs until the model shows what `isThere` waits for.
	private func watching(_ core: SecurityCore, _ model: SecurityModel, until isThere: () -> Bool) async {
		let watch = Task { await model.watch() }
		while !isThere(), !Task.isCancelled { await Task.yield() }
		watch.cancel()
	}

	@Test(.timeLimit(.minutes(1))) func nothingIsSaidBeforeEveryPasswordWasLookedAt() async {
		let core = SecurityCore()
		let model = SecurityModel(core: core, accountId: "lena", messages: Messages())
		core.send(report([reported("a")], isRated: false))
		var first = report([reported("b")])
		first.toChange = 3
		core.send(first)
		await watching(core, model) { model.report != nil }
		#expect(model.toDo == 3)
	}

	@Test(.timeLimit(.minutes(1))) func aLockTakesItAway() async {
		let core = SecurityCore()
		let model = SecurityModel(core: core, accountId: "lena", messages: Messages())
		core.send(report([reported("a")]))
		await watching(core, model) { model.report != nil }
		let locked = SecurityCore()
		let again = SecurityModel(core: locked, accountId: "lena", messages: Messages())
		locked.send(report([reported("a")]))
		let watch = Task { await again.watch() }
		while again.report == nil, !Task.isCancelled { await Task.yield() }
		locked.send(nil)
		while again.report != nil, !Task.isCancelled { await Task.yield() }
		watch.cancel()
		#expect(again.toDo == 0)
	}

	@Test(.timeLimit(.minutes(1))) func onlyACompleteCheckSaysThatNothingIsInALeak() async {
		for (unchecked, isComplete) in [(0, true), (2, false)] {
			let core = SecurityCore()
			let model = SecurityModel(core: core, accountId: "lena", messages: Messages())
			core.send(report([], leaks: LeakProgress(checkedAt: "2026-12-25T00:00:00Z", isOn: true, unchecked: unchecked)))
			await watching(core, model) { model.report != nil }
			#expect(model.isLeakCheckComplete == isComplete)
		}
	}

	@Test(.timeLimit(.minutes(1))) func theNewPasswordWaitsUntilItIsSaved() async throws {
		let core = SecurityCore()
		let messages = Messages()
		let security = SecurityModel(core: core, accountId: "lena", messages: messages)
		core.send(report([reported("shop", sameAs: "shop"), reported("blog", sameAs: "shop")]))
		await watching(core, security) { security.report != nil }
		#expect(security.others(like: "shop").map(\.itemId) == ["blog"])

		let model = ChangePasswordModel(core: core, item: shop, security: security, messages: messages)
		#expect(model.step == 1 && model.password == nil)
		await model.begin()
		#expect(model.step == 2 && model.password == "new-1")
		await model.takeAlong()
		// Bittery was locked in between.
		let unlocked = SecurityModel(core: core, accountId: "lena", messages: messages)
		#expect(unlocked.taken(for: "shop") == nil)
		await unlocked.readMade()
		let again = ChangePasswordModel(core: core, item: shop, security: unlocked, messages: messages)
		#expect(again.step == 3 && again.password == "new-1")
		// The website did not want it.
		await again.makeOther()
		#expect(again.step == 2 && again.password == "new-2" && unlocked.taken(for: "shop") == nil)
		#expect(await core.requests.contains(.makePassword(recipe: .characters(digits: true, length: 12, symbols: false))))
		await again.takeAlong()
		#expect(await again.save())
		#expect(await core.requests.contains(.setLoginPassword(accountId: "lena", itemId: "shop", password: "new-2")))
		#expect(unlocked.taken(for: "shop") == nil)
		#expect(unlocked.made.map(\.password) == ["new-2", "new-1"])
		#expect(messages.shown?.text.key == LocalizedStringResource.changeSaved.key)
	}

	/// The first answer after the Lock can come before Core has the Items.
	@Test(.timeLimit(.minutes(1))) func everyReportLooksAgainForWhatWaits() async {
		let core = SecurityCore()
		let model = SecurityModel(core: core, accountId: "lena", messages: Messages())
		let watch = Task { await model.watch() }
		core.send(report([reported("shop")]))
		while model.report == nil, !Task.isCancelled { await Task.yield() }
		_ = await core.request(.noteMadePassword(accountId: "lena", address: nil, password: "new", waitsFor: "shop"))
		core.send(nil)
		core.send(report([reported("shop"), reported("blog")]))
		while model.taken(for: "shop") == nil, !Task.isCancelled { await Task.yield() }
		watch.cancel()
		#expect(model.taken(for: "shop") == "new")
	}

	@Test func aRowSaysWhyItMattersOrHowOldItIs() throws {
		let now = try #require(moment("2026-12-25T00:00:00Z"))
		#expect(reported("a", protects: .money).word(now: now) == String(localized: .protectsMoney))
		#expect(reported("a").word(now: now).contains(String(localized: .passwordSinceYears(count: "3"))))
		#expect(reported("a", since: "2026-10-01T00:00:00Z").word(now: now).contains(String(localized: .passwordSinceThisYear)))
	}
}
