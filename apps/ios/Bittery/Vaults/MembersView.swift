import SwiftUI

/// Who sees a Vault, and what each of them may do.
struct MembersView: View {
	/// From here on people are chosen from a list with a search instead of standing here one by one.
	private static let many = 8
	let core: any CoreClient
	let accountId: String
	let vault: VaultProjection
	let deeds: VaultDeeds
	@State private var team: TeamPeople
	@State private var leaving: Leaving?
	@State private var isChoosing = false
	@State private var isSharing = false
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	private struct Leaving: Identifiable {
		let member: VaultMemberProjection
		/// How many passwords this person could see.
		let seen: Int
		var id: String { member.userId }
	}

	init(core: any CoreClient, accountId: String, vault: VaultProjection, deeds: VaultDeeds) {
		(self.core, self.accountId, self.vault, self.deeds) = (core, accountId, vault, deeds)
		_team = State(initialValue: TeamPeople(core: core, accountId: accountId))
	}

	var body: some View {
		NavigationStack {
			ScrollView {
				VStack(alignment: .leading, spacing: 0) {
					strangersNotice
					ForEach(Array(vault.members.enumerated()), id: \.element.userId) { index, member in
						line(member.name, member.email, index > 0, isYou: member.isYou, isNew: strangers.contains(member)) { role(member) }
					}
					if canManage {
						waiting
						missing
					}
					if vault.isOwned, !vault.isShared {
						Text(.membersOnlyYou).writing(.row).foregroundStyle(look.inkSoft).padding(.top, 16).padding(.bottom, 8)
						Button { isSharing = true } label: { Label { Text(.vaultShare) } icon: { Sign(.lucideUserPlus, size: 16) } }.bitteryButton(.normal, .wide)
					}
				}
				.padding(.horizontal, 20)
				.padding(.vertical, 8)
			}
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(.membersOf(vault: vault.name)))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar { ToolbarItem(placement: .confirmationAction) { Button { dismiss() } label: { Text(.done) } } }
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.question(isPresented: Binding { leaving != nil } set: { if !$0 { leaving = nil } }) { if let leaving { question(leaving) } }
		.question(isPresented: $isSharing) { ShareVaultQuestion(vault: vault, deeds: deeds) }
		.sheet(isPresented: $isChoosing) {
			PeopleChooser(title: .membersWhoSees(vault: vault.name), people: absent, chosen: []) { chosen in add(absent.filter { chosen.contains($0.userId) }) }
		}
		.showingMessages()
		.task(id: canManage) { if canManage { await team.read() } }
		.bitteryLook()
	}

	private var canManage: Bool { vault.isShared && vault.isManaged }
	private var strangers: [VaultMemberProjection] { deeds.memory.strangers(in: vault) }

	@ViewBuilder private var strangersNotice: some View {
		if !strangers.isEmpty {
			VStack(alignment: .leading, spacing: 8) {
				Text(.membersStrangers(people: peopleWord(strangers.map(\.name)))).writing(.row.medium).accessibilityAddTraits(.isHeader)
				Text(.membersStrangersText).writing(.small).foregroundStyle(look.inkSoft)
				Button { deeds.memory.acceptStrangers(vault.vaultId) } label: { Text(.membersStrangersRight) }.bitteryButton(.normal, .wide)
			}
			.padding(16)
			.surface(.inner, look.well, look.shadowWell)
			.padding(.bottom, 8)
		}
	}

	private func line(
		_ name: String, _ email: String, _ hasLine: Bool, isYou: Bool = false, isNew: Bool = false, @ViewBuilder end: () -> some View
	) -> some View {
		HStack(spacing: 12) {
			Avatar(name: name, size: 36)
			VStack(alignment: .leading, spacing: 0) {
				HStack(spacing: 5) {
					Text(verbatim: name).writing(.row).lineLimit(2)
					if isYou { Text(.membersMe).writing(.row).foregroundStyle(look.inkQuiet) }
					if isNew { Text(.membersStranger).writing(.small.medium).foregroundStyle(look.symbol) }
				}
				Text(verbatim: email).writing(.small).foregroundStyle(look.inkSoft).lineLimit(1)
			}
			.accessibilityElement(children: .combine)
			Spacer(minLength: 8)
			end()
		}
		.frame(minHeight: Sizes.spacingRow)
		.overlay(alignment: .top) { if hasLine { look.line.frame(height: 1) } }
	}

	/// Nobody changes the owner, and admins do not change each other.
	@ViewBuilder private func role(_ member: VaultMemberProjection) -> some View {
		let canChange = canManage && !member.isYou && member.role != .owner && (vault.isOwned || member.role != .admin)
		if deeds.isBusy(member.userId) {
			Spinner().accessibilityLabel(Text(.membersRoleChanging))
		} else if canChange {
			Menu {
				Picker(selection: Binding { member.role } set: { role in change(member, to: role) }) {
					ForEach([VaultProjectionRole.admin, .member, .readOnly], id: \.self) { Text($0.label).tag($0) }
				} label: { EmptyView() }
				Button(role: .destructive) { Task { leaving = Leaving(member: member, seen: await countSeen()) } } label: {
					Label { Text(.membersRemoveFrom(vault: vault.name)) } icon: { Image(.lucideLogOut) }
				}
			} label: {
				HStack(spacing: 4) {
					Text(member.role.label).writing(.small.medium)
					Sign(.lucideChevronDown, size: 14)
				}
				.foregroundStyle(look.inkSoft).frame(minHeight: 44).contentShape(.rect)
			}
			.tint(look.ink)
			.accessibilityLabel(Text(.membersRoleOf(name: firstName(member.name), role: String(localized: member.role.label))))
		} else {
			Text(member.role.label).writing(.small).foregroundStyle(look.inkQuiet)
		}
	}

	/// Who will see the Vault once they have a key.
	@ViewBuilder private var waiting: some View {
		ForEach(team.all.filter { person in person.waitingVaults.contains { $0.vaultId == vault.vaultId } }, id: \.userId) { person in
			line(person.name, person.email, true) {
				Button { Task { await deeds.give([person], person.waitingVaults.filter { $0.vaultId == vault.vaultId }) } } label: { Text(.accessGive) }
					.bitteryButton(busy: deeds.isBusy(person.userId) ? .accessGiving : nil)
			}
		}
	}

	private var absent: [TeamPageMember] {
		team.all.filter { person in
			!vault.members.contains { $0.userId == person.userId } && !person.waitingVaults.contains { $0.vaultId == vault.vaultId }
		}
	}

	/// Who is in the Team and not in this Vault.
	@ViewBuilder private var missing: some View {
		if team.isUnknown {
			Text(.membersMissingUnknown).writing(.small).foregroundStyle(look.inkQuiet).padding(.top, 16)
		} else if absent.count > Self.many {
			Button { isChoosing = true } label: { Label { Text(.membersAddPeople) } icon: { Sign(.lucideUserPlus, size: 16) } }
				.bitteryButton(.normal, .wide).padding(.top, 16)
		} else if !absent.isEmpty {
			Text(.membersMissing).writing(.small).foregroundStyle(look.inkQuiet).accessibilityAddTraits(.isHeader).padding(.top, 20)
			ForEach(Array(absent.enumerated()), id: \.element.userId) { index, person in
				line(person.name, person.email, index > 0) {
					Button { add([person]) } label: { Text(.membersAdd) }.bitteryButton(busy: deeds.isBusy(person.userId) ? .membersAdding : nil)
				}
			}
		}
	}

	private func question(_ leaving: Leaving) -> some View {
		let name = firstName(leaving.member.name)
		return Question(
			title: .membersRemoveTitle(name: name, vault: vault.name), confirm: .membersRemove(name: name), cancel: .cancel, isDangerous: true,
			busy: deeds.isBusy(leaving.id) ? .membersRemoving : nil,
			onConfirm: {
				Task {
					await deeds.remove(leaving.member, from: vault)
					self.leaving = nil
				}
			}
		) {
			point(.lucideLogOut, .membersRemoveAtOnce, .membersRemoveAtOnceText(name: name))
			if leaving.seen > 0 {
				point(
					.lucideEye, leaving.seen == 1 ? .membersCouldSeeOne(name: name) : .membersCouldSee(name: name, count: "\(leaving.seen)"), .membersCouldSeeText)
			}
		}
	}

	private func point(_ sign: ImageResource, _ title: LocalizedStringResource, _ text: LocalizedStringResource) -> some View {
		HStack(alignment: .top, spacing: 12) {
			Sign(sign).foregroundStyle(look.inkQuiet).padding(.top, 2)
			VStack(alignment: .leading, spacing: 0) {
				Text(title).writing(.row.medium)
				Text(text).writing(.small).foregroundStyle(look.inkSoft)
			}
		}
	}

	private func change(_ member: VaultMemberProjection, to role: VaultProjectionRole) {
		guard role != member.role, let new = VaultRole(rawValue: role.rawValue) else { return }
		Task { await deeds.changeRole(of: member.userId, in: vault.vaultId, to: new) }
	}

	private func add(_ people: [TeamPageMember]) {
		if people.isEmpty { return }
		Task { await deeds.give(people, [NamedVaultAccess(name: vault.name, role: .member, vaultId: vault.vaultId)]) }
	}

	private func countSeen() async -> Int {
		guard case .succeeded(.passwordsSeenCounted(let count)) = await core.request(.countPasswordsSeen(accountId: accountId, vaultIds: [vault.vaultId]))
		else { return 0 }
		return count
	}
}
