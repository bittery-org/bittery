import SwiftUI

/// A link that stands here once, for the person who was invited.
struct InvitationLink: Identifiable {
	let email: String
	let link: String
	/// What the person gets as soon as they are here.
	let vaults: [NamedVaultAccess]
	var isNew = true
	var id: String { link }
}

/// Everybody in the Team as the Server knows it, and what somebody does with them. Nothing tells this Device that
/// others join, leave or answer, so every visit asks again.
@MainActor @Observable
final class TeamModel {
	private(set) var page: TeamPageData?
	/// Why there is none.
	private(set) var problem: RuntimeErrorCode?
	/// Teams that wait for an answer of this person.
	private(set) var invitations: [MyTeamInvitation] = []
	/// The people and Invitations with whom something is going on.
	private var busy: Set<String> = []
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages
	private let memory: VaultMemory

	init(core: any CoreClient, accountId: String, messages: Messages, memory: VaultMemory) {
		(self.core, self.accountId, self.messages, self.memory) = (core, accountId, messages, memory)
	}

	var canManage: Bool { page?.team.map { $0.userRole != .member } ?? false }
	func isBusy(_ id: String) -> Bool { busy.contains(id) }
	func person(_ id: String) -> TeamPageMember? { page?.members.first { $0.userId == id } }

	/// The own line first, then who came first. With many of them somebody looks for a name.
	var people: [TeamPageMember] {
		guard let page else { return [] }
		let others = page.members.filter { $0.userId != page.user.id }
		let sorted =
			page.members.count > 8
			? others.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending } : others.sorted { $0.joinedAt < $1.joinedAt }
		return page.members.filter { $0.userId == page.user.id } + sorted
	}

	/// Whoever has joined and waits for Vaults that this person may give.
	var newcomers: [TeamPageMember] { people.filter { !$0.waitingVaults.isEmpty } }

	func read() async {
		switch await core.request(.readTeamPage(accountId: accountId)) {
		case .succeeded(.teamPage(let page)): (self.page, problem) = (page, nil)
		case .failed(let error): problem = error.code
		case .succeeded: problem = .invariantViolation
		}
		if case .succeeded(.myTeamInvitations(let invitations)) = await core.request(.listMyTeamInvitations(accountId: accountId)) {
			self.invitations = invitations
		}
	}

	func access(of userId: String) async -> TeamMemberAccess? {
		guard case .succeeded(.teamMemberAccess(let access)) = await core.request(.readTeamMemberAccess(accountId: accountId, userId: userId)) else {
			return nil
		}
		return access
	}

	func words(of userId: String?) async -> Result<KeyWords, CoreFailure> {
		switch await core.request(.readKeyWords(accountId: accountId, userId: userId)) {
		case .succeeded(.keyWordsRead(let words)): .success(words)
		case .failed(let error): .failure(CoreFailure(code: error.code))
		case .succeeded: .failure(CoreFailure(code: .invariantViolation))
		}
	}

	// MARK: Invitations

	func invite(_ email: String, as role: TeamRole, with vaults: [NamedVaultAccess]) async -> InvitationLink? {
		guard let team = page?.team else { return nil }
		var made: InvitationLink?
		await run("invite") {
			let request = RuntimeRequest.createTeamInvitation(
				accountId: accountId, email: email, role: role, teamId: team.id, vaults: vaults.map { VaultAccess(role: $0.role, vaultId: $0.vaultId) })
			switch await core.request(request) {
			case .succeeded(.teamInvitationCreated(_, let link)): made = InvitationLink(email: email, link: link, vaults: vaults)
			case .succeeded: messages.problem(.inviteUncertain)
			case .failed(let error): messages.problem(error.code == .authenticationUnavailable ? .inviteRefused : error.text)
			}
		}
		return made
	}

	/// The old one opens nothing any more.
	func newLink(for invitation: TeamPageInvitation) async -> InvitationLink? {
		var made: InvitationLink?
		await about(invitation, { .resendTeamInvitation(accountId: accountId, invitationId: invitation.id, teamId: $0) }) {
			if case .teamInvitationResent(_, let link) = $0 {
				made = InvitationLink(email: invitation.email, link: link, vaults: invitation.vaults, isNew: false)
			} else {
				messages.problem(.invitationUnclear)
			}
		}
		return made
	}

	func withdraw(_ invitation: TeamPageInvitation) async {
		await about(invitation, { .cancelTeamInvitation(accountId: accountId, invitationId: invitation.id, teamId: $0) }) {
			if case .teamInvitationCancelled = $0 { messages.say(.invitationWithdrawn) } else { messages.problem(.invitationUnclear) }
		}
	}

	func setVaults(_ vaults: [NamedVaultAccess], of invitation: TeamPageInvitation) async {
		let access = vaults.map { VaultAccess(role: $0.role, vaultId: $0.vaultId) }
		await about(invitation, { .setTeamInvitationVaults(accountId: accountId, invitationId: invitation.id, teamId: $0, vaults: access) }) {
			guard case .teamInvitationVaultsSet = $0 else { return messages.problem(.invitationUnclear) }
			messages.say(vaults.isEmpty ? .invitationVaultsNone : vaults.count == 1 ? .invitationVaultsOne : .invitationVaultsKept(count: "\(vaults.count)"))
		}
	}

	private func about(
		_ invitation: TeamPageInvitation, _ request: (String) -> RuntimeRequest, _ then: (RuntimeResponse) -> Void
	) async {
		guard let team = page?.team else { return }
		await run(invitation.id) { if let answer = await answer(to: request(team.id)) { then(answer) } }
	}

	func answer(_ invitation: MyTeamInvitation, accepts: Bool) async {
		await run(invitation.id) {
			let request: RuntimeRequest =
				accepts
				? .acceptMyTeamInvitation(accountId: accountId, invitationId: invitation.id, linkToken: nil)
				: .declineMyTeamInvitation(accountId: accountId, invitationId: invitation.id, linkToken: nil)
			switch await core.request(request) {
			case .succeeded(.myTeamInvitationUncertain): messages.problem(.errorOutcomeUnknown)
			case .failed(let error): messages.problem(accepts && error.code == .authenticationUnavailable ? .teamInvitationErrorRefused : error.text)
			case .succeeded: break
			}
		}
	}

	// MARK: People

	func changeRole(of person: TeamPageMember, to role: TeamRole) async {
		guard let team = page?.team else { return }
		await run(person.userId) {
			_ = await answer(to: .updateTeamMemberRole(accountId: accountId, role: role, teamId: team.id, userId: person.userId))
		}
	}

	/// Takes the Team and all its Vaults from a person. `vaults` are the ones that both see.
	func remove(_ person: TeamPageMember, locksAccount: Bool, vaults: [VaultProjection]) async -> Bool {
		guard let team = page?.team else { return false }
		var isDone = false
		await run(person.userId) {
			let locks = person.canBeLocked && locksAccount
			let request = RuntimeRequest.removeTeamMember(accountId: accountId, lockAccount: locks, teamId: team.id, userId: person.userId)
			guard case .memberRemoved(let membersChanged, let due, let dueForOthers)? = await answer(to: request) else { return }
			isDone = true
			if membersChanged { vaults.filter { due.contains($0.vaultId) }.forEach(memory.rememberKnown) }
			let name = firstName(person.name)
			let done: LocalizedStringResource = locks ? .personRemovedLocked(name: name) : .personRemoved(name: name)
			let rest: LocalizedStringResource? =
				membersChanged ? .personRemovedStrangers : !due.isEmpty || dueForOthers > 0 ? .personRemovedKeysDue : nil
			messages.say(rest.map { "\(String(localized: done)). \(String(localized: $0))" } ?? done)
		}
		return isDone
	}

	/// That signs the person out everywhere.
	func leave() async {
		guard let team = page?.team else { return }
		await run(team.id) { _ = await answer(to: .leaveTeam(accountId: accountId, teamId: team.id)) }
	}

	func unlock(_ account: TeamPageLockedAccount) async {
		guard let team = page?.team else { return }
		await run(account.userId) {
			if await answer(to: .unlockAccount(accountId: accountId, teamId: team.id, userId: account.userId)) != nil {
				messages.say(.accountUnlocked(name: firstName(account.name)))
			}
		}
	}

	func dismissWaiting(_ vault: NamedVaultAccess, of person: TeamPageMember) async {
		await run(person.userId) {
			_ = await answer(to: .dismissWaitingVault(accountId: accountId, userId: person.userId, vaultId: vault.vaultId))
		}
	}

	func save(name: String, picture: OwnPicture?, isPictureGone: Bool) async -> Bool {
		guard let team = page?.team else { return false }
		var isDone = false
		await run(team.id) {
			if name != team.name, await answer(to: .updateTeam(accountId: accountId, name: name, teamId: team.id)) == nil { return }
			if let picture {
				if await answer(to: .setTeamImage(accountId: accountId, image: picture.text, teamId: team.id)) == nil { return }
			} else if isPictureGone, await answer(to: .removeTeamImage(accountId: accountId, teamId: team.id)) == nil {
				return
			}
			isDone = true
			messages.say(.teamSaved)
		}
		return isDone
	}

	// MARK: Who left

	/// It goes for everybody who manages the Vaults, and nobody can bring it back.
	func hide(_ person: FormerMember) async -> Bool {
		var isDone = false
		await run(person.userId) { isDone = await answer(to: .hideFormerMember(accountId: accountId, userId: person.userId)) != nil }
		return isDone
	}

	func tickOff(_ item: ListedItem, _ isHandled: Bool = true) async {
		let request = { [accountId] in RuntimeRequest.notePasswordHandled(accountId: accountId, isHandled: $0, itemId: item.itemId) }
		guard await answer(to: request(isHandled)) != nil, isHandled else { return }
		messages.say(.formerTicked(title: item.title)) { [weak self] in Task { await self?.tickOff(item, false) } }
	}

	/// Never twice at the same time for the same person. Also a lost answer may have changed something.
	private func run(_ id: String, _ work: () async -> Void) async {
		if isBusy(id) { return }
		busy.insert(id)
		await work()
		busy.remove(id)
		await read()
	}

	/// Nothing when it did not work, and then that is said.
	private func answer(to request: RuntimeRequest) async -> RuntimeResponse? {
		switch await core.request(request) {
		case .succeeded(let response): return response
		case .failed(let error):
			if error.code != .cancelled { messages.problem(error.text) }
			return nil
		}
	}
}

extension TeamPageRole {
	var label: LocalizedStringResource {
		switch self {
		case .owner: .teamRoleOwner
		case .admin: .teamRoleAdmin
		case .member: .teamRoleMember
		}
	}
}

extension VaultRole {
	var label: LocalizedStringResource {
		switch self {
		case .owner: .vaultsCommonRoleOwner
		case .admin: .vaultsCommonRoleAdmin
		case .member: .vaultsCommonRoleMember
		case .readOnly: .vaultsCommonRoleReadOnly
		}
	}
}
