import SwiftUI

/// The form of a new Item, or of one that is there. Everything that is not in it yet can be added below.
struct EntryForm: View {
	@State private var model: EntryModel
	@State private var asksToLeave = false
	@State private var id = UUID()
	let ways: ItemPlacesProjection?
	/// The name of the person, for the holder of a new card.
	let person: String
	/// Which Item it is now. Nobody closes the form with that before everything is saved.
	let onSaved: (_ itemId: String, _ vaultId: String) -> Void
	@Environment(\.dismiss) private var dismiss
	@Environment(\.life) private var life
	@Environment(\.look) private var look

	init(model: EntryModel, ways: ItemPlacesProjection?, person: String, onSaved: @escaping (_ itemId: String, _ vaultId: String) -> Void) {
		_model = State(initialValue: model)
		(self.ways, self.person, self.onSaved) = (ways, person, onSaved)
	}

	var body: some View {
		NavigationStack {
			if let left = model.left {
				FilesLeftPage(left: left, title: model.draft[.title], isSending: model.isSaving, onSend: { finish { await model.sendLeft() } }) {
					onSaved(left.itemId, model.draft.vaultId)
					close()
				}
				.background { look.sheet.ignoresSafeArea() }
			} else {
				form
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		// Swiping the form away must not lose what somebody wrote.
		.interactiveDismissDisabled(model.isChanged || model.isSaving || model.left != nil)
		.confirmationDialog(leaveTitle, isPresented: $asksToLeave, titleVisibility: .visible) {
			Button(role: .destructive, action: close) { Text(.formLeave) }
			Button(role: .cancel) {} label: { Text(.formStay) }
		} message: {
			model.isNew ? Text(.formNewLeaveText) : Text(.formLeaveText(title: model.startTitle))
		}
		.showingMessages()
		.sensoryFeedback(.error, trigger: model.wrong) { _, now in now != nil }
		.task { await model.open() }
		// Not with every letter. Whoever leaves the app may come back to a locked one, so `Life` asks for it then.
		.task(id: model.draft) {
			try? await Task.sleep(for: .seconds(1))
			if !Task.isCancelled { await model.keep() }
		}
		.onAppear { life?.writers[id] = { [model] in await model.keep() } }
		.onDisappear { life?.writers[id] = nil }
		.bitteryLook()
	}

	private var form: some View {
			ScrollViewReader { scroll in
				ScrollView {
					VStack(spacing: 10) {
						NameLine(model: model)
						if model.hidesSomething {
							Text(.formKindHides)
								.writing(.small).foregroundStyle(look.inkSoft)
								.frame(maxWidth: .infinity, alignment: .leading)
						}
						KindLines(model: model)
						if model.draft.category != .secureNote {
							TextLine(model: model, name: .notes, label: .itemValueNote, isOptional: true, isLong: true)
						}
						OwnFields(model: model)
						FileLines(model: model)
						if model.lacksFiles {
							Text(.formKeptFiles).writing(.small).foregroundStyle(look.inkSoft).frame(maxWidth: .infinity, alignment: .leading)
						}
						TagsLine(model: model, known: ways?.tags ?? [])
						VaultLine(model: model, ways: ways)
						MoreLines(model: model)
					}
					.disabled(model.isSaving)
					.padding(.horizontal, 16)
					.padding(.vertical, 12)
				}
				.solidEdges()
				.scrollDismissesKeyboard(.interactively)
				.onChange(of: model.wrong) { _, wrong in if let wrong { withAnimation { scroll.scrollTo(wrong, anchor: .center) } } }
			}
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(model.isNew ? model.draft.category.newLabel : .itemEdit))
			.modifier(TitleMenu(isOn: model.isNew, menu: kinds))
			.navigationBarTitleDisplayMode(.inline)
			// Whoever looks at a password in here scrolls it away, too.
			.toolbarBackground(look.sheet, for: .navigationBar)
			.toolbarBackgroundVisibility(.visible, for: .navigationBar)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { if model.isChanged { asksToLeave = true } else { close() } } label: { Image(.lucideX) }
						.accessibilityLabel(Text(.cancel))
						.disabled(model.isSaving)
				}
				ToolbarItem(placement: .confirmationAction) {
					Button { save() } label: { if model.isSaving { ProgressView() } else { Text(.save) } }
						.savingButton()
						.disabled(!model.canSave || model.isSaving || isVaultGone)
						.accessibilityLabel(Text(model.isSaving ? .formSaving : .save))
				}
			}
	}

	/// Somebody has deleted it meanwhile, or taken it away. The Item needs another place first.
	private var isVaultGone: Bool { ways.map { ways in !ways.vaults.contains { $0.vaultId == model.draft.vaultId } } ?? false }

	/// Which kind of Item it becomes. What does not fit waits until somebody changes back.
	private var kinds: some View {
		Picker(selection: Binding { model.draft.category } set: { model.startOver(as: $0, holder: person) }) {
			ForEach([ItemCategory.login, .secureNote, .creditCard, .identity, .authenticator], id: \.self) { kind in
				Label { Text(kind.label) } icon: { Image(kind.sign) }.tag(kind)
			}
		} label: { Text(.itemNewOther) }
	}

	private var leaveTitle: Text { Text(model.isNew ? .formNewLeaveTitle : .formLeaveTitle) }

	private func save() { finish { await model.save() } }

	private func finish(_ work: @escaping () async -> String?) {
		Task {
			guard let itemId = await work() else { return model.isRefused ? close() : () }
			onSaved(itemId, model.draft.vaultId)
			close()
		}
	}

	private func close() {
		Task { await model.close() }
		dismiss()
	}
}

/// An empty menu would still show its arrow.
private struct TitleMenu<Menu: View>: ViewModifier {
	let isOn: Bool
	let menu: Menu

	func body(content: Content) -> some View { if isOn { content.toolbarTitleMenu { menu } } else { content } }
}

private struct NameLine: View {
	let model: EntryModel
	/// As long as somebody writes an address, each letter would ask for another picture.
	@State private var website: String?
	@FocusState private var isWriting: Bool
	@Environment(\.look) private var look

	var body: some View {
		HStack(alignment: .top, spacing: 12) {
			ItemTile(item: listed, size: 56)
			EntryLine(
				label: model.draft.category == .identity ? .itemValueEntryName : .itemValueName, hint: twins,
				error: model.wrong == .title ? .formProblemTitle : nil
			) {
				TextField(
					text: Binding { model.draft[.title] } set: { model.write(.title, $0) },
					prompt: Text(ask).foregroundStyle(look.inkQuiet)
				) { Text(.itemValueName) }
				.accessibilityLabel(Text(.itemValueName))
				.writing(.row.medium)
				.focused($isWriting)
				.frame(minHeight: 28)
				.submitLabel(.next)
			}
		}
		.task(id: model.draft[.website]) {
			if website != nil { try? await Task.sleep(for: .milliseconds(350)) }
			if !Task.isCancelled { website = hostIn(model.draft[.website]) ?? "" }
		}
		.id(TextName.title)
		.task(id: [model.draft[.title], model.draft.vaultId, "\(model.draft.category)"]) { await model.countTwins() }
		.onChange(of: isWriting) { _, isWriting in if !isWriting { Task { await model.finishName() } } }
		.onAppear { if model.isNew { isWriting = true } }
	}

	/// The picture that the Item will have in the list, as far as it is known by now.
	private var listed: ListedItem {
		ListedItem(
			category: model.draft.category, favorite: false, itemId: "", status: .pending, steps: [], title: model.draft[.title],
			vaultId: "", website: website.flatMap { $0.isEmpty ? nil : $0 })
	}

	/// Two with the same name are hard to tell apart later.
	private var twins: LocalizedStringResource? {
		if model.twins == 0 { return nil }
		let title = model.draft[.title].trimmingCharacters(in: .whitespaces)
		let better: LocalizedStringResource =
			switch model.draft.category {
			case .login, .authenticator: .formTwinLogin(title: title)
			case .creditCard: .formTwinCard(title: title)
			case .secureNote: .formTwinNote(title: title)
			case .identity: .formTwinIdentity(title: title)
			}
		return model.twins == 1
			? .formTwin(better: String(localized: better)) : .formTwins(count: "\(model.twins)", better: String(localized: better))
	}

	private var ask: LocalizedStringResource {
		switch model.draft.category {
		case .login: .formNameAskLogin
		case .creditCard: .formNameAskCard
		case .secureNote: .formNameAskNote
		case .identity: .formNameAskIdentity
		case .authenticator: .formNameAskAuthenticator
		}
	}
}

private struct OwnFields: View {
	let model: EntryModel
	@Environment(\.look) private var look

	var body: some View {
		ForEach(model.draft.fields) { field in
			let name: LocalizedStringResource = field.label.isEmpty ? .itemValueField : "\(field.label)"
			if model.draft.removed.contains(field.id) {
				GoneLine(label: name) { model.bringBack(field.id) }
			} else {
				EntryLine(label: .formFieldName, onRemove: {
					model.remove(field, from: \.fields, isEmpty: field.label.isEmpty && field.value.isEmpty)
				}) {
					WritingField(text: part(field, \.label), label: .formFieldName, placeholder: .formFieldName, takesFocus: model.fresh == field.id)
					look.line.frame(height: 1)
					WritingField(
						text: part(field, \.value), label: name, placeholder: .formFieldValue, isSecret: field.type == .password,
						isMono: field.type == .password)
				}
			}
		}
	}

	private func part(_ field: CustomField, _ path: WritableKeyPath<CustomField, String>) -> Binding<String> {
		Binding {
			model.draft.fields.first { $0.id == field.id }?[keyPath: path] ?? ""
		} set: { text in
			model.change { draft in
				if let index = draft.fields.firstIndex(where: { $0.id == field.id }) { draft.fields[index][keyPath: path] = text }
			}
		}
	}
}

/// Where the Item lies, and who sees it there.
private struct VaultLine: View {
	let model: EntryModel
	let ways: ItemPlacesProjection?
	@State private var isChoosing = false
	@Environment(\.look) private var look

	var body: some View {
		let vaults = (ways?.vaults ?? []).filter(\.canWrite)
		let vault = ways?.vaults.first { $0.vaultId == model.draft.vaultId }
		EntryLine(label: .vault, error: ways != nil && vault == nil ? .vaultMissing : nil) {
			Button { isChoosing = true } label: {
				HStack(spacing: 8) {
					if let vault {
						VaultSign(vault: vault, size: 18)
						Text(verbatim: vault.name).writing(.row)
						if vault.members.count < 2 { Text(.vaultOnlyYou).writing(.small).foregroundStyle(look.inkQuiet) }
					} else {
						Text(.vaultChoose).writing(.row).foregroundStyle(look.inkQuiet)
					}
					Spacer(minLength: 0)
					Sign(.lucideChevronDown, size: 14).foregroundStyle(look.inkQuiet)
				}
				.frame(minHeight: 28)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
		}
		.sheet(isPresented: $isChoosing) {
			Chooser(
				title: .vaultChoose, ask: .vaultFind, choices: vaults.map { Choice(id: $0.vaultId, label: $0.name, alias: $0.shortForm) },
				first: Array((ways?.recentVaultIds ?? []).prefix(6)), chosen: model.draft.vaultId,
				onChoose: { id in model.change { $0.vaultId = id } }
			) { id in if let vault = vaults.first(where: { $0.vaultId == id }) { VaultSign(vault: vault, size: 18) } }
		}
	}
}

extension ItemCategory {
	fileprivate var newLabel: LocalizedStringResource {
		switch self {
		case .login: .itemNewLogin
		case .secureNote: .itemNewNote
		case .creditCard: .itemNewCard
		case .identity: .itemNewIdentity
		case .authenticator: .itemNewAuthenticator
		}
	}
}

/// The name of a website that somebody writes, for its picture.
func hostIn(_ website: String) -> String? {
	website.trimmingCharacters(in: .whitespaces)
		.wholeMatch(of: /(?:https?:\/\/)?(?:[^\s\/?#@]*@)?((?:[^\s.:\/?#@]+\.)+[^\s.:\/?#@]{2,})(?::\d*)?(?:[\/?#].*)?/.ignoresCase())
		.map { String($0.output.1) }
}
