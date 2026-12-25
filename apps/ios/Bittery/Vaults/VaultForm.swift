import PhotosUI
import SwiftUI

@MainActor @Observable
final class VaultFormModel {
	static let longestShortForm = 5
	private static let shownWithin = 5.0

	var look: VaultLook {
		didSet {
			if look.shortForm != oldValue.shortForm { isShortFormWrong = false }
			if look.icon != oldValue.icon, !isSuggesting { (isIconOwn, newPicture, pictureUrl) = (true, nil, nil) }
		}
	}
	/// One that somebody has just chosen.
	var newPicture: OwnPicture?
	/// The one that is there already.
	private(set) var pictureUrl: String?
	var chosen: [String] = []
	private(set) var isShortFormWrong = false
	private(set) var isSaving = false
	/// The one that is changed.
	let vault: VaultProjection?
	let team: TeamPeople
	private var isIconOwn: Bool
	private var isSuggesting = false
	private let start: VaultLook
	private let core: any CoreClient
	private let deeds: VaultDeeds

	init(core: any CoreClient, accountId: String, deeds: VaultDeeds, vault: VaultProjection?, nextColor: VaultColor) {
		let look = vault.map(VaultLook.init) ?? VaultLook(color: nextColor)
		(self.core, self.deeds, self.vault, self.look, start) = (core, deeds, vault, look, look)
		(pictureUrl, isIconOwn, team) = (vault?.imageUrl, vault != nil, TeamPeople(core: core, accountId: accountId))
	}

	var isNameless: Bool { look.name.trimmingCharacters(in: .whitespaces).isEmpty }
	var hasPicture: Bool { newPicture != nil || pictureUrl != nil }
	var isChanged: Bool { look != start || newPicture != nil || pictureUrl != vault?.imageUrl || !chosen.isEmpty }

	func removePicture() { (newPicture, pictureUrl) = (nil, nil) }

	/// Until somebody has chosen one, the name decides which sign it is.
	func suggestIcon() async {
		if isIconOwn || isNameless { return }
		guard case .succeeded(.vaultIconSuggested(let icon)) = await core.request(.suggestVaultIcon(name: look.name)),
			!isIconOwn, !Task.isCancelled
		else { return }
		isSuggesting = true
		look.icon = icon
		isSuggesting = false
	}

	static func shortForm(_ written: String) -> String {
		String(written.uppercased().filter { $0.isLetter || $0.isNumber }.prefix(longestShortForm))
	}

	/// Answers with the Vault, or with nothing if it is not saved. Then the form stays. `isThere` says whether the lists
	/// know a new one: whoever goes there must not read that it does not exist.
	func save(isThere: (String) -> Bool) async -> String? {
		if isSaving || isNameless { return nil }
		// One letter is not enough to find something with.
		isShortFormWrong = look.shortForm.count == 1
		if isShortFormWrong { return nil }
		isSaving = true
		defer { isSaving = false }
		var written = look
		written.name = look.name.trimmingCharacters(in: .whitespaces)
		if let vault {
			let isGone = vault.imageUrl != nil && pictureUrl == nil
			return await deeds.change(vault, to: written, picture: newPicture, isPictureGone: isGone) ? vault.vaultId : nil
		}
		guard let made = await deeds.make(written, picture: newPicture, people: team.all.filter { chosen.contains($0.userId) }) else { return nil }
		let end = Date.now.addingTimeInterval(Self.shownWithin)
		while !isThere(made), Date.now < end { try? await Task.sleep(for: .milliseconds(50)) }
		return made
	}
}

/// Everybody else in the Team, as the Server knows it. Without a connection nobody is known.
@MainActor @Observable
final class TeamPeople {
	private(set) var all: [TeamPageMember] = []
	private(set) var isUnknown = false
	private let core: any CoreClient
	private let accountId: String

	init(core: any CoreClient, accountId: String) { (self.core, self.accountId) = (core, accountId) }

	func read() async {
		guard case .succeeded(.teamPage(let page)) = await core.request(.readTeamPage(accountId: accountId)) else { return isUnknown = true }
		(all, isUnknown) = (page.members.filter { $0.userId != page.user.id }, false)
	}
}

/// Makes a Vault, or changes what one is called and how it looks.
struct VaultForm: View {
	@State private var model: VaultFormModel
	@State private var isLookOpen: Bool
	@State private var isLeaving = false
	@State private var isChoosing = false
	/// Another one can have the same short form, and then the search shows both.
	let vaults: () -> [VaultProjection]
	let onSaved: (String) -> Void
	@FocusState private var isNaming: Bool
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(model: VaultFormModel, vaults: @escaping () -> [VaultProjection], onSaved: @escaping (String) -> Void) {
		(_model, _isLookOpen) = (State(initialValue: model), State(initialValue: model.vault != nil))
		(self.vaults, self.onSaved) = (vaults, onSaved)
	}

	private var isNew: Bool { model.vault == nil }

	var body: some View {
		NavigationStack {
			ScrollView {
				VStack(alignment: .leading, spacing: 14) {
					name
					if isLookOpen { VaultLookChoice(model: model) }
					shortForm
					if isNew, !model.team.all.isEmpty { access }
				}
				.padding(.horizontal, 16)
				.padding(.vertical, 12)
			}
			.scrollDismissesKeyboard(.interactively)
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(isNew ? .vaultNew : .vaultEdit))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { if model.isChanged { isLeaving = true } else { dismiss() } } label: { Image(.lucideX) }
						.accessibilityLabel(Text(.cancel)).disabled(model.isSaving)
				}
				ToolbarItem(placement: .confirmationAction) {
					Button { save() } label: { if model.isSaving { ProgressView() } else { Text(isNew ? .vaultMake : .save) } }
						.savingButton()
						.disabled(model.isNameless || model.isSaving)
						.accessibilityLabel(Text(model.isSaving ? .formSaving : isNew ? .vaultMake : .save))
				}
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.interactiveDismissDisabled(model.isChanged || model.isSaving)
		.confirmationDialog(Text(.formLeaveTitle), isPresented: $isLeaving, titleVisibility: .visible) {
			Button(role: .destructive) { dismiss() } label: { Text(.formLeave) }
			Button(role: .cancel) {} label: { Text(.formStay) }
		}
		.sheet(isPresented: $isChoosing) {
			PeopleChooser(title: .membersChoose, people: model.team.all, chosen: Set(model.chosen)) { chosen in
				model.chosen = model.team.all.map(\.userId).filter(chosen.contains)
			}
		}
		.showingMessages()
		.task { if isNew { await model.team.read() } }
		.task(id: model.look.name) { await model.suggestIcon() }
		.onAppear { if isNew { isNaming = true } }
		.bitteryLook()
	}

	private var name: some View {
		HStack(spacing: 14) {
			Button { withAnimation { isLookOpen.toggle() } } label: {
				VaultTile(look: model.look, imageUrl: model.pictureUrl, own: model.newPicture?.image, size: 60)
					.overlay(alignment: .bottomTrailing) {
						Sign(.lucidePencil, size: 12).foregroundStyle(look.inkSoft).frame(width: 24, height: 24)
							.surface(.circle, Ground(look.key), look.shadowKey).offset(x: 6, y: 6)
					}
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.vaultLookChange))
			EntryLine(label: .itemValueName) {
				TextField(text: $model.look.name, prompt: Text(.vaultNameAsk).foregroundStyle(look.inkQuiet)) { Text(.itemValueName) }
					.accessibilityLabel(Text(.itemValueName))
					.writing(.row.medium).focused($isNaming).frame(minHeight: 28)
			}
		}
	}

	/// A few letters that lead to a Vault from the search, like the initials of a customer.
	private var shortForm: some View {
		let written = model.look.shortForm
		let twin = vaults().first { $0.vaultId != model.vault?.vaultId && !written.isEmpty && $0.shortForm?.uppercased() == written }
		return EntryLine(
			label: .shortForm,
			hint: twin.map { .shortFormTwin(vault: $0.name) } ?? (written.isEmpty ? .shortFormWhy : .shortFormLeads(shortForm: written.lowercased())),
			error: model.isShortFormWrong ? .shortFormWrong : nil
		) {
			TextField(text: Binding { written } set: { model.look.shortForm = VaultFormModel.shortForm($0) }, prompt: Text(verbatim: "")) { Text(.shortForm) }
				.accessibilityLabel(Text(.shortForm))
				.writing(.row).textInputAutocapitalization(.characters).frame(minHeight: 28)
		}
	}

	/// Who sees the Vault besides the person who makes it.
	private var access: some View {
		let inside = model.team.all.filter { model.chosen.contains($0.userId) }
		let names = inside.map { firstName($0.name) }
		return VStack(alignment: .leading, spacing: 6) {
			Text(.vaultAccess).writing(.small).foregroundStyle(look.inkQuiet)
			ForEach(inside, id: \.userId) { person in
				HStack(spacing: 10) {
					Avatar(name: person.name, size: 28, writing: .tiny.strong)
					Text(verbatim: person.name).writing(.row)
					Spacer(minLength: 0)
					Button { model.chosen.removeAll { $0 == person.userId } } label: {
						Sign(.lucideX, size: 16).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
					.accessibilityLabel(Text(.formRemove(name: person.name)))
				}
			}
			Button { isChoosing = true } label: { Label { Text(inside.isEmpty ? .membersAddPerson : .membersPerson) } icon: { Sign(.lucidePlus, size: 16) } }
				.bitteryButton()
			Text(
				names.isEmpty ? .vaultAccessOnlyYou : names.count == 1 ? .vaultAccessOne(person: names[0]) : .vaultAccessMany(people: peopleWord(names, shown: 4))
			)
			.writing(.tiny).foregroundStyle(look.inkQuiet)
		}
	}

	private func save() {
		isNaming = false
		Task {
			guard let id = await model.save(isThere: { id in vaults().contains { $0.vaultId == id } }) else { return }
			onSaved(id)
			dismiss()
		}
	}
}

private struct VaultLookChoice: View {
	@Bindable var model: VaultFormModel
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 10) {
			Text(.vaultLook).writing(.small).foregroundStyle(look.inkQuiet)
			LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: 0)], spacing: 0) {
				ForEach(VaultColor.all, id: \.self) { color in
					let isChosen = model.look.color == color
					Button { model.look.color = color } label: {
						Circle().fill(look.color(of: color)).frame(width: 26, height: 26)
							.overlay { if isChosen { Sign(.lucideCheck, size: 14).foregroundStyle(look.sheet) } }
							.frame(width: 44, height: 44).contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
					.accessibilityLabel(Text(color.label))
					.accessibilityAddTraits(isChosen ? .isSelected : [])
				}
			}
			LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: 0)], spacing: 0) {
				ForEach(vaultSigns, id: \.name) { sign in
					let isChosen = model.look.icon == sign.name && !model.hasPicture
					Button { model.look.icon = sign.name } label: {
						Sign(vaultSign(sign.name), size: 20).foregroundStyle(isChosen ? look.color(of: model.look.color) : look.inkSoft)
							.frame(width: 44, height: 44)
							.background { if isChosen { Color.clear.surface(.circle, Ground(look.key), look.shadowKey) } }
							.contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
					.accessibilityLabel(Text(sign.label))
					.accessibilityAddTraits(isChosen ? .isSelected : [])
				}
			}
			PictureButton(hasPicture: model.hasPicture, onRemove: model.removePicture) { model.newPicture = $0 }
		}
	}
}

/// Takes an own picture, or the one that is there away.
struct PictureButton: View {
	let hasPicture: Bool
	let onRemove: () -> Void
	let onChoose: (OwnPicture) -> Void
	@State private var picked: PhotosPickerItem?
	@Environment(\.messages) private var messages

	var body: some View {
		Group {
			if hasPicture {
				Button(action: onRemove) { Label { Text(.pictureRemove) } icon: { Sign(.lucideImagePlus, size: 16) } }.bitteryButton()
			} else {
				PhotosPicker(selection: $picked, matching: .images) { OwnPictureLabel() }.bitteryButton()
			}
		}
		.onChange(of: picked) { _, picked in
			guard let picked else { return }
			self.picked = nil
			Task {
				if let data = try? await picked.loadTransferable(type: Data.self), let picture = OwnPicture(data) { onChoose(picture) }
				else { messages?.problem(.pictureWrongKind) }
			}
		}
	}
}

private struct OwnPictureLabel: View {
	var body: some View { Label { Text(.pictureOwn) } icon: { Sign(.lucideImagePlus, size: 16) } }
}

/// Several people at once.
struct PeopleChooser: View {
	let title: LocalizedStringResource
	let people: [TeamPageMember]
	let chosen: Set<String>
	let onApply: (Set<String>) -> Void

	var body: some View {
		ManyChooser(
			title: title, ask: .membersFind, choices: people.map { Choice(id: $0.userId, label: $0.name, alias: $0.email, detail: $0.email) }, chosen: chosen, onApply: onApply
		) { id in Avatar(name: people.first { $0.userId == id }?.name ?? "", size: 28, writing: .tiny.strong) }
	}
}

/// Several Vaults at once.
struct VaultsChooser: View {
	let title: LocalizedStringResource
	let vaults: [VaultProjection]
	let chosen: Set<String>
	let onApply: (Set<String>) -> Void

	var body: some View {
		ManyChooser(
			title: title, ask: .vaultFind, choices: vaults.map { Choice(id: $0.vaultId, label: $0.name, alias: $0.shortForm) }, chosen: chosen,
			onApply: onApply
		) { id in if let vault = vaults.first(where: { $0.vaultId == id }) { VaultSign(vault: vault, size: 18) } }
	}
}

struct ManyChooser<ChoiceSign: View>: View {
	let title: LocalizedStringResource
	let ask: LocalizedStringResource
	let choices: [Choice]
	let onApply: (Set<String>) -> Void
	let sign: (String) -> ChoiceSign
	@State private var chosen: Set<String>
	@State private var query = ""
	@Environment(\.dismiss) private var dismiss

	init(
		title: LocalizedStringResource, ask: LocalizedStringResource, choices: [Choice], chosen: Set<String>,
		onApply: @escaping (Set<String>) -> Void, @ViewBuilder sign: @escaping (String) -> ChoiceSign
	) {
		(self.title, self.ask, self.choices, self.onApply, self.sign) = (title, ask, choices, onApply, sign)
		_chosen = State(initialValue: chosen)
	}

	var body: some View {
		NavigationStack {
			List(choices.filter { query.isEmpty || $0.label.localizedStandardContains(query) || $0.alias?.localizedStandardContains(query) == true }) { choice in
				let isIn = chosen.contains(choice.id)
				Button { if isIn { chosen.remove(choice.id) } else { chosen.insert(choice.id) } } label: {
					HStack(spacing: 10) {
						sign(choice.id)
						ChoiceWords(choice: choice)
						Spacer()
						if isIn { Sign(.lucideCheck, size: 16) }
					}
					.frame(minHeight: 48)
					.contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
				.accessibilityAddTraits(isIn ? .isSelected : [])
				.listRowBackground(Color.clear)
				.listRowSeparator(.hidden)
				.listRowInsets(.init(top: 0, leading: 20, bottom: 0, trailing: 20))
			}
			.listStyle(.plain)
			.scrollContentBackground(.hidden)
			.searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: Text(ask))
			.navigationTitle(Text(title))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar {
				ToolbarItem(placement: .confirmationAction) {
					Button {
						onApply(chosen)
						dismiss()
					} label: { Text(.uiApply) }.savingButton()
				}
			}
		}
		.presentationDetents([.medium, .large])
		.sheetGround()
		.bitteryLook()
	}
}
