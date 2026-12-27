import SwiftUI

/// Everybody in the Team, and whoever is invited.
struct TeamPage: View {
	let model: TeamModel
	let deeds: VaultDeeds
	let vaults: [VaultProjection]
	let formerMembers: [FormerMember]
	let onPerson: (String) -> Void
	let onFormer: (String) -> Void
	@State private var isInviting = false
	@State private var isEditing = false
	@State private var link: InvitationLink?
	@State private var changed: Asked?
	@State private var withdrawn: Asked?
	@Environment(\.usesDesktopServer) private var usesDesktopServer
	@Environment(\.look) private var look
	@Environment(\.dynamicTypeSize) private var typeSize

	private struct Asked: Identifiable {
		let invitation: TeamPageInvitation
		var id: String { invitation.id }
	}

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				if let page = model.page { content(page) }
				else if let problem = model.problem {
					EmptyPlace(sign: .lucideWifiOff, title: problem.text) {
						Button { Task { await model.read() } } label: { Text(.tryAgain) }.bitteryButton(.normal, .big)
					}
				} else { LoadingRows() }
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.refreshable { await model.read() }
		.navigationTitle(Text(.navItemTeam))
		.toolbarTitleDisplayMode(.inlineLarge)
		.task { await model.read() }
		.sheet(isPresented: $isInviting) { InviteSheet(model: model, vaults: givable) }
		.sheet(item: $link) { InviteSheet(model: model, vaults: givable, sent: $0) }
		.sheet(item: $changed) { InvitationVaultsSheet(model: model, invitation: $0.invitation, vaults: givable) }
		.sheet(isPresented: $isEditing) { if let team = model.page?.team { TeamForm(model: model, team: team) } }
		.question(isPresented: Binding { withdrawn != nil } set: { if !$0 { withdrawn = nil } }) {
			if let invitation = withdrawn?.invitation {
				Question(
					title: .invitationWithdrawQuestion, text: .invitationWithdrawText(email: invitation.email), confirm: .invitationWithdraw, cancel: .cancel,
					isDangerous: true, busy: model.isBusy(invitation.id) ? .invitationWithdrawing : nil,
					onConfirm: {
						Task {
							await model.withdraw(invitation)
							withdrawn = nil
						}
					}
				) {}
			}
		}
	}

	private var givable: [VaultProjection] { vaults.filter { $0.isShared && $0.isManaged } }

	@ViewBuilder private func content(_ page: TeamPageData) -> some View {
		let isAlone = page.members.count + page.invitations.count < 2
		VStack(spacing: 12) {
			ForEach(model.newcomers, id: \.userId) { NewcomerNotice(person: $0, model: model, deeds: deeds, vaults: vaults) }
			ForEach(formerMembers.filter { !$0.passwords.isEmpty }, id: \.userId) { person in
				FormerNotice(person: person, vaults: vaults, model: model) { onFormer(person.userId) }
			}
		}
		.padding(.bottom, 12)
		rows(model.people, id: \.userId) { person in
			Button { onPerson(person.userId) } label: { row(person, isMe: person.userId == page.user.id) }.buttonStyle(PressedStyle())
		}
		if isAlone {
			EmptyPlace(sign: .lucideUsers, title: .teamAlone, text: .teamAloneText) { if model.canManage && !usesDesktopServer { inviteButton(.main) } }
		} else if model.canManage && !usesDesktopServer {
			inviteButton(.normal).padding(.top, 14)
		}
		if model.canManage, let team = page.team {
			if !page.invitations.isEmpty {
				heading(.invitationsOpen)
				rows(page.invitations, id: \.id, content: invitation)
			}
			heading(.teamItself)
			rows([team], id: \.id) { team in
				Button { isEditing = true } label: {
					line(Avatar(name: team.name, size: 36), team.name, String(localized: .teamItselfText)) {
						Sign(.lucidePencil, size: 16).foregroundStyle(look.inkQuiet)
					}
				}
				.buttonStyle(PressedStyle())
			}
			if !page.lockedAccounts.isEmpty {
				heading(.accountsLocked)
				rows(page.lockedAccounts, id: \.userId) { account in
					line(
						Avatar(name: account.name, size: 36), account.name,
						String(localized: .accountLockedBy(person: account.lockedBy, date: longDate(account.lockedAt)))
					) {
						Button { Task { await model.unlock(account) } } label: { Text(.accountUnlock) }.bitteryButton(.quiet)
							.disabled(model.isBusy(account.userId)).accessibilityLabel(Text(.accountUnlockFor(name: account.name)))
					}
				}
			}
		}
	}

	private func inviteButton(_ kind: ButtonKind) -> some View {
		Button { isInviting = true } label: { Label { Text(.invitePerson) } icon: { Sign(.lucideUserPlus, size: 16) } }.bitteryButton(kind, .wide)
	}

	private func heading(_ text: LocalizedStringResource) -> some View {
		Text(text).writing(.small.strong).foregroundStyle(look.inkSoft).accessibilityAddTraits(.isHeader)
			.padding(.horizontal, Sizes.spacingInset).padding(.top, 24).padding(.bottom, 8)
	}

	private func rows<Entry>(_ entries: [Entry], id: KeyPath<Entry, String>, @ViewBuilder content: @escaping (Entry) -> some View) -> some View {
		let (first, last) = (entries.first?[keyPath: id], entries.last?[keyPath: id])
		return VStack(spacing: 0) {
			ForEach(entries, id: id) { entry in
				let isFirst = entry[keyPath: id] == first
				content(entry)
					.overlay(alignment: .top) { if !isFirst { RowLine() } }
					.background { Paper(isFirst: isFirst, isLast: entry[keyPath: id] == last) }
			}
		}
	}

	private func line(_ picture: Avatar, _ title: String, _ detail: String, mark: String? = nil, @ViewBuilder end: () -> some View) -> some View {
		// Large text needs the whole width for the name.
		let isLarge = typeSize.isAccessibilitySize
		let (row, name) = (isLarge ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4)) : AnyLayout(HStackLayout(spacing: 8)),
			isLarge ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(spacing: 6)))
		return HStack(spacing: Sizes.spacingMid) {
			picture
			row {
				VStack(alignment: .leading, spacing: 0) {
					name {
						Text(verbatim: title).writing(.row.medium).lineLimit(isLarge ? 3 : 1)
						if let mark { Text(verbatim: mark).writing(.small).foregroundStyle(look.inkQuiet) }
					}
					Text(verbatim: detail).writing(.small).foregroundStyle(look.inkSoft).lineLimit(isLarge ? 3 : 2)
				}
				if !isLarge { Spacer(minLength: 0) }
				end()
			}
			if isLarge { Spacer(minLength: 0) }
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 6)
		.frame(minHeight: Sizes.spacingRow)
		.contentShape(.rect)
	}

	private func row(_ person: TeamPageMember, isMe: Bool) -> some View {
		let mark = [isMe ? String(localized: .membersMe) : nil, person.role == .member ? nil : String(localized: person.role.label)].compactMap(\.self)
		return line(Avatar(name: person.name, size: 36), person.name, person.email, mark: mark.isEmpty ? nil : mark.joined(separator: " ")) {
			HStack(spacing: 4) {
				Text(vaultWord(person)).writing(.small).foregroundStyle(look.inkQuiet)
				Sign(.lucideChevronRight, size: 14).foregroundStyle(look.inkQuiet)
			}
		}
		.accessibilityElement(children: .combine)
	}

	private func vaultWord(_ person: TeamPageMember) -> LocalizedStringResource {
		let (count, waiting) = (vaults.seen(by: person.userId).count, person.waitingVaults.count)
		if count > 1 { return .personVaults(count: "\(count)") }
		if count == 1 { return .personOneVault }
		return waiting > 1 ? .personVaultsWait(count: "\(waiting)") : waiting == 1 ? .personOneVaultWaits : .personNoVaults
	}

	private func invitation(_ invitation: TeamPageInvitation) -> some View {
		let hasDeclined = invitation.status == .declined
		let end = moment(invitation.expiresAt)
		let date = end?.formatted(.dateTime.day().month(.wide)) ?? ""
		let state: LocalizedStringResource =
			hasDeclined ? .invitationDeclined : (end ?? .distantPast) < .now ? .invitationWasUntil(date: date) : .invitationUntil(date: date)
		return VStack(alignment: .leading, spacing: 0) {
			line(Avatar(name: invitation.email, size: 36), invitation.email, "\(String(localized: invitation.role.label)), \(String(localized: state))") {
				Button { if hasDeclined { Task { await model.withdraw(invitation) } } else { withdrawn = Asked(invitation: invitation) } } label: {
					Sign(.lucideX, size: 16).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
				.disabled(model.isBusy(invitation.id))
				.accessibilityLabel(Text(hasDeclined ? .invitationRemoveFor(email: invitation.email) : .invitationWithdrawFor(email: invitation.email)))
			}
			if !hasDeclined {
				HStack(spacing: 8) {
					if !givable.isEmpty {
						Button { changed = Asked(invitation: invitation) } label: {
							let count = invitation.vaults.count
							Text(count == 0 ? .personGiveVaults : count == 1 ? .personOneVault : .personVaults(count: "\(count)"))
						}
						.bitteryButton()
						.accessibilityLabel(Text(.invitationVaultsFor(email: invitation.email)))
					}
					if !usesDesktopServer {
						Button { Task { link = await model.newLink(for: invitation) } } label: { Text(.invitationNewLink) }
							.bitteryButton().disabled(model.isBusy(invitation.id))
							.accessibilityLabel(Text(.invitationNewLinkFor(email: invitation.email)))
					}
				}
				.padding(.leading, Sizes.spacingInset + 36 + Sizes.spacingMid)
				.padding(.bottom, 8)
			}
		}
	}
}

extension [VaultProjection] {
	/// The ones that a person has together with whoever looks at them.
	func seen(by userId: String) -> [(vault: VaultProjection, member: VaultMemberProjection)] {
		compactMap { vault in vault.members.first { $0.userId == userId }.map { (vault, $0) } }
	}
}

/// "Karla ist da": who it is, what they wait for, and one button that gives them all of it.
struct NewcomerNotice: View {
	let person: TeamPageMember
	let model: TeamModel
	let deeds: VaultDeeds
	let vaults: [VaultProjection]
	@Environment(\.look) private var look

	var body: some View {
		let (name, waiting) = (firstName(person.name), person.waitingVaults)
		VaultNotice(
			sign: .lucideUserPlus,
			title: waiting.count == 1 ? .newcomerOne(name: name, vault: waiting[0].name) : .newcomer(name: name, count: "\(waiting.count)"),
			text: "\(person.email)"
		) {
			VStack(alignment: .leading, spacing: 8) {
				ForEach(waiting, id: \.vaultId) { wish in
					HStack(spacing: 8) {
						if let vault = vaults.first(where: { $0.vaultId == wish.vaultId }) { VaultSign(vault: vault, size: 16) }
						Text(verbatim: wish.name).writing(.row)
						Spacer(minLength: 0)
						Text(wish.role.label).writing(.small).foregroundStyle(look.inkQuiet)
					}
				}
				Unfolding(label: .keyWordsOf(name: name)) { PersonWords(model: model, userId: person.userId, name: name) }
				Button {
					Task {
						await deeds.give([person], waiting)
						await model.read()
					}
				} label: { Text(.accessGive) }
				.bitteryButton(.main, .wide, busy: deeds.isBusy(person.userId) ? .accessGiving : nil)
			}
		}
		.padding(.horizontal, -16)
	}
}

/// Something that only some people want to see.
struct Unfolding<Content: View>: View {
	let label: LocalizedStringResource
	var summary: LocalizedStringResource?
	@ViewBuilder let content: () -> Content
	@State private var isOpen = false
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 8) {
			Button { isOpen.toggle() } label: {
				HStack(spacing: 6) {
					Text(label).writing(.small.medium)
					Spacer(minLength: 8)
					if let summary { Text(summary).writing(.small).foregroundStyle(look.inkQuiet).multilineTextAlignment(.trailing) }
					Sign(.lucideChevronDown, size: 14).foregroundStyle(look.inkQuiet).rotationEffect(.degrees(isOpen ? 180 : 0))
				}
				.foregroundStyle(look.inkSoft)
				.frame(minHeight: 44)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityAddTraits(isOpen ? .isSelected : [])
			if isOpen { content() }
		}
	}
}

/// Eight words that stand for one key. Whoever wants to be sure compares them with the other person.
struct KeyWordsView: View {
	let model: TeamModel
	/// Nothing for the own ones.
	let userId: String?
	@State private var words: Result<KeyWords, CoreFailure>?
	/// The other person may use Bittery in the other language, and both have to see the same words.
	@State private var isGerman = Locale.current.language.languageCode == .german
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 8) {
			switch words {
			case nil: Spinner()
			case .failure(let error): Text(error.code == .connectionRequired ? .keyWordsOffline : error.code.text).writing(.small).foregroundStyle(look.inkSoft)
			case .success(let words):
				LazyVGrid(columns: [GridItem(.adaptive(minimum: 120), alignment: .leading)], alignment: .leading, spacing: 6) {
					ForEach(Array((isGerman ? words.de : words.en).enumerated()), id: \.offset) { index, word in
						HStack(spacing: 6) {
							Text(verbatim: "\(index + 1)").writing(.tiny).foregroundStyle(look.inkQuiet).accessibilityHidden(true)
							Text(verbatim: word).writing(.row.medium)
						}
					}
				}
				.environment(\.locale, Locale(identifier: isGerman ? "de" : "en"))
				Button { isGerman.toggle() } label: { Text(isGerman ? .keyWordsInEnglish : .keyWordsInGerman) }.bitteryButton()
			}
		}
		.task { words = await model.words(of: userId) }
	}
}

/// The words of somebody else, with what to do if they are not the ones that this person sees.
struct PersonWords: View {
	let model: TeamModel
	let userId: String
	let name: String
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 8) {
			KeyWordsView(model: model, userId: userId)
			Text(.keyWordsDiffer(name: name)).writing(.small).foregroundStyle(look.inkQuiet)
		}
	}
}
