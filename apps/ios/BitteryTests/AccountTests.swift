import Foundation
import PDFKit
import Testing
@testable import Bittery

@MainActor
struct AccountTests {
	private actor AccountCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private var answers: [RuntimeOutcome]

		init(_ answers: RuntimeOutcome...) { self.answers = answers }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			switch request {
			case .readCurrentUser: return .succeeded(.currentUser(user: CurrentUserData(hasRecoveryKey: true, passwordChangedAt: "2026-01-01T00:00:00Z", role: .owner)))
			case .readDeviceSessions: return .succeeded(.deviceSessions(sessions: []))
			default:
				requests.append(request)
				// Nobody has prepared an answer.
				return answers.isEmpty ? .failed(RuntimeError(code: .invariantViolation, message: "")) : answers.removeFirst()
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { await self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { AsyncThrowingStream { _ in } }
	}

	private func model(_ core: AccountCore) -> AccountModel { AccountModel(core: core, accountId: "lena", messages: Messages()) }

	private let kit = EmergencyKit(
		email: "lena@brandt.example", recoveryKey: "R1-ABCDEF-ABCDEF-ABCDE-ABCDE-ABCDE-ABCDE-ABCDE", secretKey: "A3-ABCDEF-ABCDEF-ABCDE-ABCDE-ABCDE",
		serverUrl: "https://bittery.example/open#abcd-efgh")
	private let code = "bittery:emergency-kit?v=1&email=lena%40brandt.example&server=https%3A%2F%2Fbittery.example"

	@Test func theSheetHasOnePageWithEverythingAndTheWebFindsTheKitInItsKeywords() async throws {
		let paper = KitPaper(kit: kit, name: "Lena Brandt", code: code)
		let document = try #require(PDFDocument(data: paper.data))
		#expect(document.pageCount == 1)
		let text = try #require(document.string).filter { !$0.isWhitespace && $0 != "\u{200B}" }
		for part in [kit.secretKey, kit.recoveryKey, "LenaBrandt", "bittery.example/open#abcd-efgh"] { #expect(text.contains(try #require(part))) }
		let keywords = document.documentAttributes?[PDFDocumentAttribute.keywordsAttribute] as? [String]
		#expect(keywords?.joined().contains("bittery:emergency-kit?") == true)

		// The app reads its own sheet back from the picture of the code.
		let file = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).pdf")
		try paper.data.write(to: file)
		defer { try? FileManager.default.removeItem(at: file) }
		#expect(await KitFile.text(in: file) == code)
	}

	@Test func whatLiesInTheTrashIsCountedBeforeAnAccountIsDeleted() async {
		let vaults = ["privat", "kita"].map {
			VaultProjection(color: .blue, icon: "house", keyRotationDue: false, members: [], name: $0, role: .owner, shortForm: nil, vaultId: $0, vaultType: .personal)
		}
		let counted = { RuntimeOutcome.succeeded(.vaultItemsCounted(items: $0, trashed: $1)) }
		let core = AccountCore(counted(4, 2), counted(1, 0), counted(4, 2), .failed(RuntimeError(code: .accountLocked, message: "")))
		#expect(await model(core).countItems(in: vaults) == 7)
		#expect(await core.requests == vaults.map { .countVaultItems(accountId: "lena", vaultId: $0.vaultId) })
		#expect(await model(core).countItems(in: vaults) == nil)
	}

	@Test func aChangeWithoutAnAnswerIsNotAFailure() async {
		let failed = { RuntimeOutcome.failed(RuntimeError(code: $0, message: "")) }
		let model = model(AccountCore(
			failed(.outcomeUnknown), failed(.credentialsRejected), failed(.notApplied), failed(.authenticationUnavailable), failed(.connectionRequired), .succeeded(.credentialsChanged(unlocked: false)),
			.succeeded(.credentialsChanged(unlocked: true))))
		var said: [String] = []
		for _ in 0..<7 {
			switch await model.change(.recoveryKey, with: "password", refused: .kitNotChanged) {
			case .unknown: said.append("unknown")
			case .wrongPassword: said.append("wrong")
			case .refused(let text): said.append(text.key)
			case .locked: said.append("locked")
			case .changed: said.append("changed")
			}
		}
		#expect(said == [
			"unknown", "wrong", LocalizedStringResource.kitNotChanged.key, LocalizedStringResource.kitNotChanged.key, RuntimeErrorCode.connectionRequired.text.key, "locked", "changed",
		])
	}

	/// Some last for hours. Where the Server says nothing, the text does not promise anything either.
	@Test func aLimitNamesItsEndIfTheServerKnowsIt() {
		func said(after seconds: Int?) -> LocalizedStringResource {
			let problem = TeamPageProblem(code: .rateLimited, message: "", requestId: "", retryAfterSeconds: seconds, retryable: true, status: 429)
			return RuntimeError(code: .rateLimited, message: "", teamPageProblem: problem).said(or: .kitNotChanged)
		}
		#expect(said(after: nil).key == LocalizedStringResource.errorTooOften.key)
		#expect(said(after: 90).key == LocalizedStringResource.errorTooOftenUntil(time: "").key)
		let tomorrow = Date.now.addingTimeInterval(86_400 + 59).formatted(.dateTime.weekday(.wide))
		#expect(String(localized: said(after: 86_400)).contains(tomorrow))
	}

	@Test func whoeverHasNoRoomForAFileReadsHowMuchThereIs() {
		func said(_ megabytes: Int?) -> LocalizedStringResource {
			let problem = TeamPageProblem(
				code: .fileLimitReached, limitMegabytes: megabytes, message: "", requestId: "", retryAfterSeconds: nil, retryable: false, status: 409)
			return RuntimeError(code: .fileLimitReached, message: "", teamPageProblem: problem).text
		}
		#expect(String(localized: said(5_120)).contains((Int64(5) << 30).formatted(.byteCount(style: .memory))))
		#expect(said(nil).key == LocalizedStringResource.errorFileLimit.key)
	}

	@Test func thisDeviceComesFirstAndThenTheLastOne() {
		func device(_ id: String, _ at: String, isThis: Bool = false) -> DeviceSession {
			DeviceSession(createdAt: "", id: id, isCurrentSession: isThis, lastActiveAt: at, platform: "ios")
		}
		let sorted = AccountModel.sorted([device("old", "1"), device("this", "0", isThis: true), device("new", "2")])
		#expect(sorted.map(\.id) == ["this", "new", "old"])
	}

	@Test func theOwnDeviceIsNotSignedOutHere() async {
		let core = AccountCore(.succeeded(.currentDeviceSessionRevokeRefused(sessionId: "this")), .succeeded(.deviceSessionRevoked(sessionId: "other")))
		let model = model(core)
		let device = DeviceSession(createdAt: "", id: "this", isCurrentSession: true, lastActiveAt: "", platform: "ios")
		#expect(await !model.signOut(device))
		#expect(model.messages.shown?.text.key == LocalizedStringResource.deviceIsThisOne.key)
		#expect(await model.signOut(device))
	}
}
