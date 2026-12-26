import Foundation
import Testing
@testable import Bittery

@MainActor
struct TeamTests {
	private actor TeamCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private var answers: [RuntimeOutcome] = []
		private let page: TeamPageData

		init(_ page: TeamPageData) { self.page = page }

		func next(_ answer: RuntimeOutcome) { answers.append(answer) }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			switch request {
			case .readTeamPage: return .succeeded(.teamPage(page: page))
			case .listMyTeamInvitations: return .succeeded(.myTeamInvitations(invitations: []))
			default:
				requests.append(request)
				// Nobody has prepared an answer.
				return answers.isEmpty ? .failed(RuntimeError(code: .invariantViolation, message: "")) : answers.removeFirst()
			}
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { await self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { AsyncThrowingStream { _ in } }
	}

	private func person(_ id: String, _ name: String, joined: String, role: TeamPageRole = .member, waits: Bool = false) -> TeamPageMember {
		TeamPageMember(
			canBeLocked: true, email: "\(id)@brandt.example", joinedAt: joined, name: name, role: role, userId: id,
			waitingVaults: waits ? [NamedVaultAccess(name: "Haus", role: .member, vaultId: "haus")] : [])
	}

	private func page(role: TeamPageRole = .owner) -> TeamPageData {
		TeamPageData(
			invitations: [], lockedAccounts: [],
			members: [person("mila", "Mila Brandt", joined: "3", waits: true), person("jonas", "Jonas Brandt", joined: "2"), person("lena", "Lena Brandt", joined: "4", role: role)],
			team: TeamPageDetails(
				createdAt: "", id: "team", memberCount: "3", name: "Familie Brandt", ownerId: "lena", ownerName: "Lena Brandt", updatedAt: "", userRole: role,
				waitingVaultCount: 0),
			user: TeamPageUser(email: "lena@brandt.example", id: "lena", name: "Lena Brandt"))
	}

	private func model(_ core: TeamCore, _ messages: Messages = Messages()) async -> TeamModel {
		let memory = VaultMemory(accountId: "lena", store: UserDefaults(suiteName: "test.\(UUID().uuidString)")!)
		let model = TeamModel(core: core, accountId: "lena", messages: messages, memory: memory)
		await model.read()
		return model
	}

	@Test func theOwnLineComesFirstAndThenWhoCameFirst() async {
		let model = await model(TeamCore(page()))
		#expect(model.people.map(\.userId) == ["lena", "jonas", "mila"])
		#expect(model.newcomers.map(\.userId) == ["mila"])
		#expect(model.canManage)
	}

	@Test func aMemberManagesNothing() async {
		#expect(await !model(TeamCore(page(role: .member))).canManage)
	}

	@Test func anInvitationHasALinkOrSaysThatNobodyKnows() async {
		let core = TeamCore(page())
		let messages = Messages()
		let model = await model(core, messages)
		await core.next(.succeeded(.teamInvitationCreated(invitationId: "i", link: "https://example.org/invite#token")))
		let wish = NamedVaultAccess(name: "Haus", role: .readOnly, vaultId: "haus")
		#expect(await model.invite("karla@ohm.example", as: .member, with: [wish])?.link == "https://example.org/invite#token")
		#expect(await core.requests == [
			.createTeamInvitation(
				accountId: "lena", email: "karla@ohm.example", role: .member, teamId: "team", vaults: [VaultAccess(role: .readOnly, vaultId: "haus")])
		])
		await core.next(.succeeded(.teamInvitationUncertain))
		#expect(await model.invite("karla@ohm.example", as: .member, with: []) == nil)
		#expect(messages.shown?.text.key == LocalizedStringResource.inviteUncertain.key)
	}

	/// `notApplied` is about an earlier change of a Vault, and says nothing about the address or the Invitation.
	@Test func whatTheServerRefusesIsExplainedAndNothingElseIs() async {
		let core = TeamCore(page())
		let messages = Messages()
		let model = await model(core, messages)
		let invitation = MyTeamInvitation(expiresAt: "2027-01-01T10:00:00Z", id: "i", invitedBy: "Karla Ohm", role: .member, teamId: "ohm", teamName: "Ohm")
		func said(_ code: RuntimeErrorCode, _ act: () async -> Void) async -> String? {
			await core.next(.failed(RuntimeError(code: code, message: "")))
			await act()
			return messages.shown?.text.key
		}
		let invite = { _ = await model.invite("karla@ohm.example", as: .member, with: []) }
		#expect(await said(.authenticationUnavailable, invite) == LocalizedStringResource.inviteRefused.key)
		#expect(await said(.notApplied, invite) == LocalizedStringResource.errorNotApplied.key)
		#expect(await said(.authenticationUnavailable) { await model.answer(invitation, accepts: true) } == LocalizedStringResource.teamInvitationErrorRefused.key)
		#expect(await said(.notApplied) { await model.answer(invitation, accepts: true) } == LocalizedStringResource.errorNotApplied.key)
		#expect(await said(.authenticationUnavailable) { await model.answer(invitation, accepts: false) } == LocalizedStringResource.mobileErrorUnexpected.key)
	}

	@Test func anAccountIsOnlyLockedWhenSomebodyWantsItAndTheServerCan() async throws {
		let core = TeamCore(page())
		let model = await model(core)
		var jonas = try #require(model.person("jonas"))
		await core.next(.succeeded(.memberRemoved(membersChanged: false, vaultIdsDue: [], vaultsDueForOthers: 0)))
		#expect(await model.remove(jonas, locksAccount: true, vaults: []))
		jonas.canBeLocked = false
		await core.next(.failed(RuntimeError(code: .accessDenied, message: "")))
		#expect(await !model.remove(jonas, locksAccount: true, vaults: []))
		#expect(await core.requests == [
			.removeTeamMember(accountId: "lena", lockAccount: true, teamId: "team", userId: "jonas"),
			.removeTeamMember(accountId: "lena", lockAccount: false, teamId: "team", userId: "jonas"),
		])
	}

	@Test func theTimeIsSaidInWords() throws {
		let now = try #require(moment("2026-12-25T12:00:00Z"))
		#expect(ago("2026-12-25T11:59:40Z", now: now) == String(localized: .timeJustNow))
		#expect(ago("2026-12-25T11:48:00Z", now: now).contains("12"))
		#expect(ago("2026-12-22T11:00:00Z", now: now).contains("3"))
		#expect(nameOfDevice("Firefox on Windows", browser: "Firefox", system: "Windows") == String(localized: .deviceSoftware(browser: "Firefox", system: "Windows")))
		#expect(nameOfDevice("Bittery on iOS 26.5", browser: nil, system: "iOS") == String(localized: .deviceSoftware(browser: "Bittery", system: "iOS 26.5")))
		#expect(nameOfDevice("Werkstatt-PC", browser: "Firefox", system: "Windows") == "Werkstatt-PC")
	}
}
