import SwiftUI

/// What the Team wants from this person, above all Items.
struct TeamNotices: View {
	let model: TeamModel
	let deeds: VaultDeeds
	let vaults: [VaultProjection]
	let onTeam: () -> Void

	var body: some View {
		VStack(spacing: 12) {
			ForEach(model.invitations, id: \.id, content: invitation)
			if let ownWait { VaultNotice(sign: .lucideClock, title: ownWait, text: nil) {} }
			newcomers
		}
	}

	private func invitation(_ invitation: MyTeamInvitation) -> some View {
		let date = moment(invitation.expiresAt)?.formatted(.dateTime.day().month(.wide)) ?? ""
		return VaultNotice(
			sign: .lucideUserPlus, title: .invitationTo(team: invitation.teamName), text: .invitationFrom(person: invitation.invitedBy, date: date)
		) {
			HStack(spacing: 8) {
				Button { Task { await model.answer(invitation, accepts: false) } } label: { Text(.authInviteActionDecline) }.bitteryButton(.normal, .wide)
				Button { Task { await model.answer(invitation, accepts: true) } } label: { Text(.dashboardPendingActionAccept) }.bitteryButton(.main, .wide)
			}
			.disabled(model.isBusy(invitation.id))
		}
	}

	/// Who still has to give this person Vaults, and how many.
	private var ownWait: LocalizedStringResource? {
		guard let team = model.page?.team, team.waitingVaultCount > 0 else { return nil }
		let name = team.invitedBy.map(firstName) ?? String(localized: .somebodyInTeam)
		return team.waitingVaultCount == 1 ? .ownWaitOne(name: name) : .ownWait(name: name, count: "\(team.waitingVaultCount)")
	}

	/// Here it can be hidden, and it stays under Team.
	@ViewBuilder private var newcomers: some View {
		let people = model.newcomers.filter { person in !person.waitingVaults.allSatisfy { deeds.memory.isHidden(wish(person, $0)) } }
		if !people.isEmpty {
			let names = people.map { firstName($0.name) }
			VaultNotice(
				sign: .lucideUserPlus,
				title: people.count > 1 ? .newcomersWait(people: peopleWord(names, shown: 3))
					: people[0].waitingVaults.count == 1 ? .newcomerOne(name: names[0], vault: people[0].waitingVaults[0].name)
					: .newcomer(name: names[0], count: "\(people[0].waitingVaults.count)"),
				text: nil
			) {
				HStack(spacing: 8) {
					Button(action: onTeam) { Text(.newcomersLook) }.bitteryButton(.main)
					Button { deeds.memory.hide(people.flatMap { person in person.waitingVaults.map { wish(person, $0) } }) } label: { Text(.formerHide) }.bitteryButton(.quiet)
				}
			}
		}
	}

	private func wish(_ person: TeamPageMember, _ vault: NamedVaultAccess) -> String { "\(person.userId)/\(vault.vaultId)" }
}
