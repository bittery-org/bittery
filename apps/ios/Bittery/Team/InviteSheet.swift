import SwiftUI

/// Invites one person into the Team. Bittery makes the link, and the person who invites sends it.
struct InviteSheet: View {
	let model: TeamModel
	/// The ones that this person may give to others.
	let vaults: [VaultProjection]
	@State private var sent: InvitationLink?
	@State private var email = ""
	@State private var role = TeamRole.member
	@State private var wishes: [NamedVaultAccess] = []
	@State private var problem: LocalizedStringResource?
	@State private var isCopied = false
	@State private var isLeaving = false
	@State private var sending: InvitationLink?
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look
	@Environment(Copier.self) private var copier
	@Environment(\.isSceneCaptured) private var isCaptured

	init(model: TeamModel, vaults: [VaultProjection], sent: InvitationLink? = nil) {
		(self.model, self.vaults, _sent) = (model, vaults, State(initialValue: sent))
	}

	var body: some View {
		NavigationStack {
			ScrollView {
				VStack(alignment: .leading, spacing: 18) { if let sent { link(sent) } else { form } }
					.padding(.horizontal, 16)
					.padding(.vertical, 12)
					.frame(maxWidth: .infinity, alignment: .leading)
			}
			.scrollDismissesKeyboard(.interactively)
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(sent == nil ? .invitePerson : .inviteLink))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { if sent != nil, !isCopied { isLeaving = true } else { dismiss() } } label: { Image(.lucideX) }
						.accessibilityLabel(Text(.uiClose)).disabled(model.isBusy("invite"))
				}
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.interactiveDismissDisabled(model.isBusy("invite") || (sent != nil && !isCopied))
		.confirmationDialog(Text(.shareLeaveTitle), isPresented: $isLeaving, titleVisibility: .visible) {
			Button(role: .destructive) { dismiss() } label: { Text(.shareLeave) }
			Button(role: .cancel) {} label: { Text(.shareStay) }
		} message: { Text(.shareLeaveText) }
		.sheet(item: $sending) { link in
			if let url = URL(string: link.link) {
				SendSheet(url: url, title: .inviteLink) { isCopied = true }.presentationDetents([.medium, .large]).ignoresSafeArea()
			}
		}
		.showingMessages()
		.bitteryLook()
	}

	@ViewBuilder private var form: some View {
		Field(label: .signInEmail, text: $email, error: problem)
			.keyboardType(.emailAddress).textInputAutocapitalization(.never)
			.onChange(of: email) { problem = nil }
		VStack(alignment: .leading, spacing: 6) {
			Text(.inviteRole).writing(.small).foregroundStyle(look.inkQuiet)
			Segmented(label: .inviteRole, value: role, options: [(.member, .teamRoleMember), (.admin, .teamRoleAdmin)]) { role = $0 }
			if role == .admin { Text(.inviteRoleAdmin).writing(.small).foregroundStyle(look.inkQuiet) }
		}
		if !vaults.isEmpty { WishedVaults(wishes: $wishes, vaults: vaults) }
		Text(.inviteBrowser).writing(.small).foregroundStyle(look.inkSoft)
		Button { Task { await send() } } label: { Text(.inviteMake) }.bitteryButton(.main, .wide, busy: model.isBusy("invite") ? .inviteSending : nil)
	}

	private func send() async {
		// An Account keeps its address in lower case, and an Invitation has to match it.
		let address = email.trimmingCharacters(in: .whitespaces).lowercased()
		guard isEmail(address) else { return problem = .signInEmailInvalid }
		sent = await model.invite(address, as: role, with: wishes)
	}

	@ViewBuilder private func link(_ sent: InvitationLink) -> some View {
		let next: LocalizedStringResource = sent.vaults.isEmpty ? .inviteVaultsLater : .inviteThenGive(vaults: peopleWord(sent.vaults.map(\.name), shown: 4))
		Text(verbatim: "\(String(localized: .inviteSendLink(email: sent.email))) \(String(localized: next))").writing(.row).foregroundStyle(look.inkSoft)
		VStack(alignment: .leading, spacing: 10) {
			if isCaptured { HiddenSecret() } else { Text(verbatim: sent.link).writing(.secret).privacySensitive() }
			HStack(spacing: 8) {
				Button {
					copier.copySecret(sent.link, of: "invitation", named: sent.id)
					isCopied = true
				} label: { Text(isCopied ? .shareIsCopied : .shareCopy) }
				.bitteryButton(isCopied ? .normal : .main)
				Button { sending = sent } label: { Label { Text(.itemShare) } icon: { Sign(.lucideShare, size: 16) } }.bitteryButton()
			}
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.well, look.shadowWell)
	}
}

/// What somebody gets as soon as they have joined: which Vaults, and what they may do in each.
struct WishedVaults: View {
	@Binding var wishes: [NamedVaultAccess]
	let vaults: [VaultProjection]
	@State private var isChoosing = false
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 6) {
			Text(.vaults).writing(.small).foregroundStyle(look.inkQuiet)
			ForEach(wishes, id: \.vaultId) { wish in
				HStack(spacing: 10) {
					if let vault = vaults.first(where: { $0.vaultId == wish.vaultId }) { VaultSign(vault: vault, size: 18) }
					Text(verbatim: wish.name).writing(.row)
					Spacer(minLength: 8)
					RoleMenu(role: wish.role, name: wish.name, remove: .wishedVaultsLeaveOut) { role in
						if let role, let index = wishes.firstIndex(of: wish) { wishes[index].role = role } else { wishes.removeAll { $0 == wish } }
					}
				}
				.frame(minHeight: 44)
			}
			Button { isChoosing = true } label: { Label { Text(.vault) } icon: { Sign(.lucidePlus, size: 16) } }.bitteryButton()
			Text(wishes.isEmpty ? .wishedVaultsWhat : .wishedVaultsWait).writing(.tiny).foregroundStyle(look.inkQuiet)
		}
		.sheet(isPresented: $isChoosing) {
			VaultsChooser(title: .wishedVaultsChoose, vaults: vaults, chosen: Set(wishes.map(\.vaultId))) { chosen in
				wishes = vaults.filter { chosen.contains($0.vaultId) }.map { vault in
					wishes.first { $0.vaultId == vault.vaultId } ?? NamedVaultAccess(name: vault.name, role: .member, vaultId: vault.vaultId)
				}
			}
		}
	}
}

struct RoleMenu: View {
	let role: VaultRole
	/// Whose role it is, or in which Vault.
	let name: String
	let remove: LocalizedStringResource
	/// Nothing takes it away.
	let onChange: (VaultRole?) -> Void
	@Environment(\.look) private var look

	var body: some View {
		Menu {
			Picker(selection: Binding { role } set: { if $0 != role { onChange($0) } }) {
				ForEach([VaultRole.admin, .member, .readOnly], id: \.self) { Text($0.label).tag($0) }
			} label: { EmptyView() }
			Button(role: .destructive) { onChange(nil) } label: { Label { Text(remove) } icon: { Image(.lucideLogOut) } }
		} label: {
			HStack(spacing: 4) {
				Text(role.label).writing(.small.medium)
				Sign(.lucideChevronDown, size: 14)
			}
			.foregroundStyle(look.inkSoft).frame(minHeight: 44).contentShape(.rect)
		}
		.tint(look.ink)
		.accessibilityLabel(Text(.membersRoleOf(name: name, role: String(localized: role.label))))
	}
}

/// Changes what somebody gets who has not answered their Invitation yet.
struct InvitationVaultsSheet: View {
	let model: TeamModel
	let invitation: TeamPageInvitation
	let vaults: [VaultProjection]
	@State private var wishes: [NamedVaultAccess]
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(model: TeamModel, invitation: TeamPageInvitation, vaults: [VaultProjection]) {
		(self.model, self.invitation, self.vaults, _wishes) = (model, invitation, vaults, State(initialValue: invitation.vaults))
	}

	var body: some View {
		BottomSheet {
			Text(.invitationVaults).writing(.lead).accessibilityAddTraits(.isHeader)
			Text(verbatim: invitation.email).writing(.row).foregroundStyle(look.inkSoft).padding(.bottom, 14)
			WishedVaults(wishes: $wishes, vaults: vaults)
			Button {
				Task {
					await model.setVaults(wishes, of: invitation)
					dismiss()
				}
			} label: { Text(.save) }
			.bitteryButton(.main, .wide, busy: model.isBusy(invitation.id) ? .formSaving : nil)
			.padding(.top, 20)
		}
		.interactiveDismissDisabled(model.isBusy(invitation.id))
	}
}

/// What the Team is called and how it looks. Whoever is invited reads it first.
struct TeamForm: View {
	private static let longestName = 200
	let model: TeamModel
	let team: TeamPageDetails
	@State private var name: String
	@State private var picture: OwnPicture?
	@State private var pictureUrl: String?
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(model: TeamModel, team: TeamPageDetails) {
		(self.model, self.team, _name, _pictureUrl) = (model, team, State(initialValue: team.name), State(initialValue: team.imageUrl))
	}

	var body: some View {
		BottomSheet {
			Text(.teamItself).writing(.lead).accessibilityAddTraits(.isHeader)
			Text(.teamItselfText).writing(.row).foregroundStyle(look.inkSoft).padding(.bottom, 14)
			Field(label: .teamName, text: $name)
			HStack(spacing: 14) {
				OwnFace(name: name, url: pictureUrl, own: picture?.image)
				PictureButton(hasPicture: picture != nil || pictureUrl != nil, onRemove: { (picture, pictureUrl) = (nil, nil) }) { picture = $0 }
			}
			.padding(.top, 14)
			Button {
				Task {
					let written = String(name.trimmingCharacters(in: .whitespaces).prefix(Self.longestName))
					if await model.save(name: written, picture: picture, isPictureGone: team.imageUrl != nil && pictureUrl == nil) { dismiss() }
				}
			} label: { Text(.save) }
			.bitteryButton(.main, .wide, busy: model.isBusy(team.id) ? .formSaving : nil)
			.disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
			.padding(.top, 20)
		}
	}
}

/// The picture of a Team or a person, or the letters of its name.
struct OwnFace: View {
	let name: String
	var url: String?
	/// One that is not sent yet.
	var own: UIImage?
	var size: CGFloat = 44
	@State private var loaded: UIImage?
	@Environment(\.pictures) private var pictures

	var body: some View {
		ZStack {
			if let picture = own ?? loaded { Image(uiImage: picture).resizable().scaledToFill() } else { Avatar(name: name, size: size) }
		}
		.frame(width: size, height: size)
		.clipShape(.circle)
		.accessibilityHidden(true)
		.task(id: url) { loaded = if let url { await pictures?.own(url) } else { nil } }
	}
}
