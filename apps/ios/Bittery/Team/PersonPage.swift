import SwiftUI

/// What somebody may do in the Team, and which Vaults this person shares with them.
struct PersonPage: View {
	let core: any CoreClient
	let accountId: String
	let userId: String
	let model: TeamModel
	let deeds: VaultDeeds
	let vaults: [VaultProjection]
	let onGone: () -> Void
	@State private var access: TeamMemberAccess?
	@State private var isUnknown = false
	@State private var isGiving = false
	@State private var leaving: Leaving?
	@State private var isLeaving = false
	@State private var locksAccount = false
	@Environment(\.look) private var look

	/// Out of one Vault, or out of the Team.
	private struct Leaving {
		var vault: (vault: VaultProjection, member: VaultMemberProjection)?
		/// How many passwords this person could see.
		let seen: Int
	}

	var body: some View {
		ScrollView {
			if let person = model.person(userId) { content(person) } else if model.page == nil { LoadingRows().padding(.horizontal, 16) }
		}
		.navigationTitle(Text(verbatim: model.person(userId)?.name ?? ""))
		.navigationBarTitleDisplayMode(.inline)
		.task {
			if model.page == nil { await model.read() }
			guard model.canManage, !isMe else { return }
			access = await model.access(of: userId)
			isUnknown = access == nil
		}
		.onChange(of: model.person(userId) == nil) { _, isGone in if isGone, model.page != nil { onGone() } }
		.sheet(isPresented: $isGiving) {
			if let person = model.person(userId) {
				VaultsChooser(title: .personWhichVaults(name: firstName(person.name)), vaults: more(person), chosen: []) { chosen in
					give(person, more(person).filter { chosen.contains($0.vaultId) }.map { NamedVaultAccess(name: $0.name, role: .member, vaultId: $0.vaultId) })
				}
			}
		}
		.question(isPresented: Binding { leaving != nil } set: { if !$0 { leaving = nil } }) {
			if let leaving, let person = model.person(userId) { question(leaving, person) }
		}
		.question(isPresented: $isLeaving) {
			if let team = model.page?.team {
				Question(
					title: .teamLeaveQuestion(team: team.name), text: .teamLeaveText, confirm: .teamLeave, cancel: .cancel, isDangerous: true,
					busy: model.isBusy(team.id) ? .teamLeaving : nil, onConfirm: { Task { await model.leave() } }
				) {}
			}
		}
	}

	private var isMe: Bool { model.page?.user.id == userId }

	/// The ones that this person may give and that the other one does not have.
	private func more(_ person: TeamPageMember) -> [VaultProjection] {
		vaults.filter { vault in
			vault.isShared && vault.isManaged && !vault.members.contains { $0.userId == userId } && !person.waitingVaults.contains { $0.vaultId == vault.vaultId }
		}
	}

	private func give(_ person: TeamPageMember, _ vaults: [NamedVaultAccess]) {
		if vaults.isEmpty { return }
		Task {
			await deeds.give([person], vaults)
			await model.read()
		}
	}

	@ViewBuilder private func content(_ person: TeamPageMember) -> some View {
		VStack(alignment: .leading, spacing: 20) {
			HStack(spacing: 14) {
				Avatar(name: person.name, size: 56)
				VStack(alignment: .leading, spacing: 0) {
					Text(verbatim: person.name).writing(.title).accessibilityAddTraits(.isHeader)
					Text(verbatim: person.email).writing(.small).foregroundStyle(look.inkQuiet)
				}
			}
			if !isMe { role(person) }
			ofVaults(person)
			if !isMe {
				VStack(alignment: .leading, spacing: 0) {
					if model.canManage {
						devices
						links
					}
					Unfolding(label: .keyWordsOfPerson, summary: .keyWordsShow) { PersonWords(model: model, userId: userId, name: firstName(person.name)) }
				}
			}
			if isMe, person.role != .owner {
				Button { isLeaving = true } label: { Text(.teamLeave) }.bitteryButton(.quietDanger)
			} else if model.canManage, !isMe, person.role != .owner {
				Button { Task { leaving = Leaving(seen: await countSeen(vaults.seen(by: userId).map(\.vault))) } } label: { Text(.personRemove) }.bitteryButton(.quietDanger)
			}
		}
		.padding(.horizontal, 20)
		.padding(.vertical, 16)
		.frame(maxWidth: .infinity, alignment: .leading)
	}

	private func role(_ person: TeamPageMember) -> some View {
		VStack(alignment: .leading, spacing: 6) {
			Text(.personRole).writing(.small).foregroundStyle(look.inkQuiet)
			if model.canManage, person.role != .owner {
				Segmented(label: .personRole, value: person.role, options: [(.member, .teamRoleMember), (.admin, .teamRoleAdmin)]) { role in
					Task { await model.changeRole(of: person, to: role == .admin ? .admin : .member) }
				}
				.disabled(model.isBusy(userId))
			} else {
				Text(person.role.label).writing(.row)
			}
			Text(person.role == .member ? .personRoleMemberText : .personRoleAdminText).writing(.small).foregroundStyle(look.inkQuiet)
		}
	}

	/// The ones that both see, the ones they wait for, and the ones only they see.
	private func ofVaults(_ person: TeamPageMember) -> some View {
		let shared = vaults.seen(by: userId)
		let hidden = (access?.vaults ?? []).filter { other in !shared.contains { $0.vault.vaultId == other.id } }
		return VStack(alignment: .leading, spacing: 0) {
			Text(.vaults).writing(.small).foregroundStyle(look.inkQuiet).padding(.bottom, 4)
			ForEach(shared, id: \.vault.vaultId) { vault, member in
				line(vault.name, VaultSign(vault: vault, size: 18)) {
					// Nobody changes the owner, and admins do not change each other.
					if vault.isShared, vault.isManaged, !member.isYou, member.role != .owner, vault.isOwned || member.role != .admin {
						if deeds.isBusy(userId) { Spinner() } else {
							RoleMenu(role: VaultRole(rawValue: member.role.rawValue) ?? .member, name: vault.name, remove: .membersRemoveFrom(vault: vault.name)) { role in
								Task {
									if let role { await deeds.changeRole(of: userId, in: vault.vaultId, to: role) }
									else { leaving = Leaving(vault: (vault, member), seen: await countSeen([vault])) }
								}
							}
						}
					} else {
						Text(member.role.label).writing(.small).foregroundStyle(look.inkQuiet)
					}
				}
			}
			ForEach(person.waitingVaults, id: \.vaultId) { wish in
				line(wish.name, vaults.first { $0.vaultId == wish.vaultId }.map { VaultSign(vault: $0, size: 18) }) {
					Text(verbatim: "\(String(localized: wish.role.label)), \(String(localized: .personVaultWaits))").writing(.small).foregroundStyle(look.inkQuiet)
					Button { Task { await model.dismissWaiting(wish, of: person) } } label: {
						Sign(.lucideX, size: 16).foregroundStyle(look.inkQuiet).frame(width: 40, height: 44).contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
					.disabled(model.isBusy(userId))
					.accessibilityLabel(Text(.personVaultNotGive(vault: wish.name)))
				}
			}
			ForEach(hidden, id: \.id) { vault in
				line(vault.name, nil, note: .personVaultHidden) { Text(vault.role.label).writing(.small).foregroundStyle(look.inkQuiet) }
			}
			if shared.isEmpty, person.waitingVaults.isEmpty, hidden.isEmpty { Text(.personNoVault).writing(.row).foregroundStyle(look.inkSoft) }
			if !isMe {
				let busy: LocalizedStringResource? = deeds.isBusy(userId) ? .accessGiving : nil
				HStack(spacing: 8) {
					if !person.waitingVaults.isEmpty {
						Button { give(person, person.waitingVaults) } label: { Text(.accessGive) }.bitteryButton(.main, busy: busy)
					}
					if !more(person).isEmpty {
						Button { isGiving = true } label: { Label { Text(.personGiveVaults) } icon: { Sign(.lucidePlus, size: 16) } }
							.bitteryButton(busy: person.waitingVaults.isEmpty ? busy : nil)
					}
				}
				.padding(.top, 8)
			}
		}
	}

	private func line(_ name: String, _ sign: VaultSign?, note: LocalizedStringResource? = nil, @ViewBuilder end: () -> some View) -> some View {
		HStack(spacing: 10) {
			if let sign { sign } else { Sign(.lucideFolder).foregroundStyle(look.inkQuiet) }
			Text(verbatim: name).writing(.row).lineLimit(1)
			if let note { Text(note).writing(.small).foregroundStyle(look.inkQuiet) }
			Spacer(minLength: 8)
			end()
		}
		.frame(minHeight: 48)
	}

	/// Where somebody is signed in. Only to look at.
	private var devices: some View {
		let all = (access?.devices ?? []).sorted { $0.lastActiveAt > $1.lastActiveAt }
		let when = all.first.map { ago($0.lastActiveAt) } ?? ""
		let summary: LocalizedStringResource =
			access == nil ? nothingYet : all.isEmpty ? .personNoDevice : all.count == 1 ? .personOneDevice(when: when) : .personDevices(count: "\(all.count)", when: when)
		return Unfolding(label: .devices, summary: summary) {
			ForEach(all, id: \.id) { device in
				VStack(alignment: .leading, spacing: 0) {
					Text(verbatim: nameOfDevice(device.deviceName, browser: device.browserName, system: device.osName)).writing(.row)
					Text(.deviceLast(when: ago(device.lastActiveAt))).writing(.small).foregroundStyle(look.inkSoft)
				}
			}
		}
	}

	private var links: some View {
		let open = (access?.shareLinks ?? []).filter { $0.status == .active && !$0.isExpired }
		let summary: LocalizedStringResource =
			access == nil ? nothingYet : open.isEmpty ? .personNoLink : open.count == 1 ? .personOneLink : .personLinkCount(count: "\(open.count)")
		return Unfolding(label: .personLinks, summary: summary) {
			ForEach(open, id: \.id) { link in
				VStack(alignment: .leading, spacing: 0) {
					Text(link.allowedEmail.map { .shareOnly(people: $0) } ?? .shareAnyone).writing(.row)
					Text(verbatim: "\(String(localized: timeLeft(until: link.expiresAt))), \(String(localized: openedWord(link.accessCount)))").writing(.small)
						.foregroundStyle(look.inkSoft)
				}
			}
		}
	}

	private var nothingYet: LocalizedStringResource { isUnknown ? .personUnknown : "" }

	private func question(_ leaving: Leaving, _ person: TeamPageMember) -> some View {
		let name = firstName(person.name)
		let shared = vaults.seen(by: userId).map(\.vault)
		let access: LocalizedStringResource =
			leaving.vault != nil ? .membersRemoveAtOnceText(name: name)
			: shared.isEmpty ? .personRemoveSessions(name: name) : .personRemoveAccess(name: name, vaults: peopleWord(shared.map(\.name), shown: 3))
		return Question(
			title: leaving.vault.map { .membersRemoveTitle(name: name, vault: $0.vault.name) } ?? .personRemoveQuestion(name: name),
			confirm: .membersRemove(name: name), cancel: .cancel, isDangerous: true,
			busy: deeds.isBusy(userId) || model.isBusy(userId) ? .membersRemoving : nil,
			onConfirm: {
				Task {
					if let (vault, member) = leaving.vault {
						await deeds.remove(member, from: vault)
						self.leaving = nil
					} else if await model.remove(person, locksAccount: locksAccount, vaults: shared) {
						self.leaving = nil
						onGone()
					}
				}
			}
		) {
			WhatLeavingMeans(name: name, access: access, seen: leaving.seen)
			if leaving.vault == nil, person.canBeLocked {
				Toggle(isOn: $locksAccount) {
					VStack(alignment: .leading, spacing: 0) {
						Text(.accountLock).writing(.row.medium)
						Text(.accountLockText(name: name)).writing(.small).foregroundStyle(look.inkSoft)
					}
				}
				.tint(look.main)
			}
		}
	}

	private func countSeen(_ vaults: [VaultProjection]) async -> Int {
		guard case .succeeded(.passwordsSeenCounted(let count)) = await core.request(.countPasswordsSeen(accountId: accountId, vaultIds: vaults.map(\.vaultId)))
		else { return 0 }
		return count
	}
}

/// What somebody has to know before they take Vaults from a person.
struct WhatLeavingMeans: View {
	let name: String
	let access: LocalizedStringResource
	/// How many passwords this person could see.
	let seen: Int
	@Environment(\.look) private var look

	var body: some View {
		point(.lucideLogOut, .membersRemoveAtOnce, access)
		if seen > 0 { point(.lucideEye, seen == 1 ? .membersCouldSeeOne(name: name) : .membersCouldSee(name: name, count: "\(seen)"), .membersCouldSeeText) }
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
}
