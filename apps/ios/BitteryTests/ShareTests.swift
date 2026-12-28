import Foundation
import Testing
@testable import Bittery

@MainActor
struct ShareTests {
	/// Makes links, and fails for the people it is told to.
	private actor ShareCore: CoreClient {
		private(set) var drafts: [CreateShareDraft] = []
		private var failures: [String: RuntimeErrorCode]
		private let disabled: Bool
		/// Runs while the Server makes the first link.
		private let meanwhile: @Sendable () async -> Void

		init(failures: [String: RuntimeErrorCode] = [:], disabled: Bool = false, meanwhile: @escaping @Sendable () async -> Void = {}) {
			(self.failures, self.meanwhile, self.disabled) = (failures, meanwhile, disabled)
		}

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			if case .findServer = request { return .succeeded(.serverSearched(answer: .found(sendsMail: false, serverUrl: ""))) }
			guard case .createShare(_, let draft, let itemId) = request else {
				return .succeeded(.itemShareLinks(accountId: "lena", baseShareUrl: "", itemId: "shop", links: []))
			}
			drafts.append(draft)
			if disabled {
				let problem = TeamPageProblem(code: .shareLinksDisabled, message: "", requestId: "", retryAfterSeconds: nil, retryable: false, status: 403)
				return .failed(RuntimeError(code: .accessDenied, message: "", teamPageProblem: problem))
			}
			if drafts.count == 1 { await meanwhile() }
			if let code = failures.removeValue(forKey: draft.allowedEmail ?? "") { return .failed(RuntimeError(code: code, message: "")) }
			let link = CreatedShareLink(
				expiresAt: "2027-01-01T10:00:00Z", shareUrl: "https://example.org/share/\(drafts.count)")
			return .succeeded(.shareLinkCreated(accountId: "lena", itemId: itemId, link: link))
		}

		func request(_ request: RuntimeRequest, file: Int32) async -> RuntimeOutcome { await self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> {
			AsyncThrowingStream { $0.finish() }
		}
	}

	private func model(_ core: ShareCore, isOnlyCode: Bool = false) -> ShareModel {
		let data: PublicItemDraft =
			isOnlyCode ? .authenticator(data: AuthenticatorItemData(title: "Shop", totpSecret: "JBSWY3DPEHPK3PXP")) : .login(data: PublicLoginItemData(title: "Shop"))
		return ShareModel(
			core: core,
			item: ItemProjection(
				accountId: "lena", changedBy: .you, createdAt: "", data: data, favorite: false, itemId: "shop", status: .authoritative,
				updatedAt: "", vaultId: "privat"))
	}

	@Test func disabledLinksExplainWhyNothingWasCreated() async {
		let model = model(ShareCore(disabled: true))
		await model.create()
		#expect(model.problem?.key == LocalizedStringResource.shareAdminDisabled.key)
		#expect(model.links.isEmpty)
	}

	@Test func withoutMailNobodyIsAskedForACode() async {
		let model = model(ShareCore())
		model.isForPeople = true
		await model.askAboutMail("https://example.org")
		#expect(!model.sendsMail && !model.isForPeople)
	}

	@Test func aListBecomesOneAddressAfterTheOther() {
		for list in [
			"lisa@example.org, tom@example.org,lisa@example.org", "lisa@example.org tom@example.org", "lisa@example.org\ntom@example.org\n",
			"Lisa@Example.org; tom@example.org;", "Lisa Ohm <lisa@example.org>, Tom Kern <tom@example.org>",
			"\"Ohm, Lisa\" <lisa@example.org>, \"Kern, Tom\" <tom@example.org>", "Ohm, Lisa <lisa@example.org>; Kern, Tom <tom@example.org>",
		] {
			let taken = takeAddresses(in: list)
			#expect(taken.addresses == ["lisa@example.org", "tom@example.org"])
			#expect(taken.rest.isEmpty)
		}
		let odd = takeAddresses(in: "lisa@example.org, tom@example, Mila Brandt")
		#expect(odd.addresses == ["lisa@example.org"])
		#expect(odd.rest == ["tom@example", "Mila Brandt"])
	}

	/// What is pasted, what is taken, and what stays in the field. Web and Android have the same table.
	@Test(arguments: [
		("Ada <ada@example.org> Bob <bob@example.org>", ["ada@example.org", "bob@example.org"], ""),
		("Ada <ada@example> Bob <bob@example.org>", ["bob@example.org"], "ada@example"),
		("tom@example.org Ada <ada@example.org> Mila", ["tom@example.org", "ada@example.org"], "Mila"),
		("Ada <>", [], "Ada <>"),
		("Ada <ada@example.org", [], "Ada <ada@example.org"),
		("\"tom@example.org\"", ["tom@example.org"], ""),
		("\"tom@example.org\" <ada@example.org>", ["ada@example.org"], ""),
		("tom@example Ada <ada@example.org>", ["ada@example.org"], "tom@example"),
		("\"tom@example.org", ["tom@example.org"], ""),
		("\"Kern, Tom\"", [], "\"Kern, Tom\""),
	] as [(String, [String], String)])
	func nothingInAListDisappears(pasted: String, addresses: [String], field: String) {
		let taken = takeAddresses(in: pasted)
		#expect(taken.addresses == addresses && taken.rest.joined(separator: ", ") == field)
	}

	@Test func aLinkForAnyoneCarriesWhatSomebodyChose() async throws {
		let core = ShareCore()
		let model = model(core)
		(model.isOnce, model.isNamed, model.validity) = (true, false, ._1day)
		await model.create()
		let draft = try #require(await core.drafts.first)
		#expect(draft.accessMode == .anyone && draft.allowedEmail == nil && draft.expiresIn == ._1day)
		#expect(draft.isOneTimeUse && !draft.showSenderName && !draft.includeOneTimeSecret)
		#expect(model.links.map(\.url) == ["https://example.org/share/1"])
		#expect(model.uncopied.count == 1)
		model.noteCopied(model.links.map(\.id))
		#expect(model.uncopied.isEmpty)
	}

	@Test func anItemThatIsOnlyACodeSharesTheCode() async {
		#expect(model(ShareCore(), isOnlyCode: true).hasCode)
		#expect(!model(ShareCore()).hasCode)
	}

	@Test func eachPersonGetsTheirOwnLinkAndOneFailureCanBeTriedAgain() async throws {
		let core = ShareCore(failures: ["tom@example.org": .accessDenied])
		let model = model(core)
		model.isForPeople = true
		model.written = "lisa@example.org tom@example.org mila@example.org"
		await model.create()
		#expect(model.links.map(\.email) == ["lisa@example.org", "tom@example.org", "mila@example.org"])
		#expect(model.links.map { $0.url != nil } == [true, false, true])
		#expect(model.links[1].problem != nil)
		await model.retry(model.links[1])
		#expect(model.links[1].url != nil && model.links[1].problem == nil)
		#expect(await core.drafts.allSatisfy { $0.accessMode == .emailRestricted })
	}

	/// Somebody touches the switches while the links are being made.
	@Test func whatWasChosenAtTheStartCountsForEveryLinkAndEveryTry() async {
		final class Late: @unchecked Sendable { @MainActor var model: ShareModel? }
		let late = Late()
		let core = ShareCore(failures: ["tom@example.org": .accessDenied]) {
			await MainActor.run {
				guard let model = late.model else { return }
				(model.isOnce, model.isNamed, model.validity, model.hasCode) = (false, true, ._30days, true)
			}
		}
		let model = model(core)
		late.model = model
		(model.isForPeople, model.isOnce, model.isNamed, model.validity) = (true, true, false, ._1hour)
		model.written = "lisa@example.org tom@example.org"
		await model.create()
		await model.retry(model.links[1])
		#expect(await core.drafts.count == 3)
		#expect(await core.drafts.allSatisfy { $0.isOneTimeUse && !$0.showSenderName && $0.expiresIn == ._1hour && !$0.includeOneTimeSecret })
		#expect(model.terms?.isOnce == true)
	}

	/// Core has asked three times by then, and does not say it in any other way.
	@Test(arguments: [RuntimeErrorCode.connectionRequired, .outcomeUnknown])
	func withoutAnAnswerNobodyElseIsAsked(code: RuntimeErrorCode) async {
		let core = ShareCore(failures: ["lisa@example.org": code])
		let model = model(core)
		model.isForPeople = true
		model.written = "lisa@example.org tom@example.org"
		await model.create()
		#expect(await core.drafts.count == 1)
		#expect(model.links.isEmpty && model.problem != nil)
	}

	@Test func whatIsNoAddressStaysInTheFieldAndNothingIsMade() async {
		let core = ShareCore()
		let model = model(core)
		model.isForPeople = true
		await model.create()
		#expect(model.addressProblem != nil)
		model.written = "lisa@example.org, tom@example"
		await model.create()
		#expect(model.addresses == ["lisa@example.org"] && model.written == "tom@example" && model.addressProblem != nil)
		#expect(await core.drafts.isEmpty)
	}
}
