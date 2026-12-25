import SwiftUI

/// Everything that is not in the form yet and could be.
struct MoreLines: View {
	let model: EntryModel
	@State private var isChoosing = false
	@State private var isUnreadable = false

	var body: some View {
		VStack(alignment: .leading, spacing: 4) { menu }
	}

	@ViewBuilder private var menu: some View {
		Menu {
			ofKind
			if model.draft.category != .secureNote { line(.text(.notes), .itemValueNote, .lucideFileText) }
			line(.tags, .tags, .lucideTag)
			Button { isChoosing = true } label: { Label { Text(.itemValueFile) } icon: { Image(.lucidePaperclip) } }
			Button { model.add(CustomField(id: UUID().uuidString, label: "", type: .text, value: ""), to: \.fields) } label: {
				Label { Text(.formOwnField) } icon: { Image(.lucidePencil) }
			}
			Button { model.add(CustomField(id: UUID().uuidString, label: "", type: .password, value: ""), to: \.fields) } label: {
				Label { Text(.formSecretField) } icon: { Image(.lucideLock) }
			}
			if model.draft.category == .authenticator || model.draft.hasStoredKey || !model.draft[.codeKey].isEmpty {
				line(.codeKind, .formCodeKind, .lucideSettings)
			}
		} label: {
			Label { Text(.formMore) } icon: { Sign(.lucidePlus, size: 16) }
		}
		.bitteryButton(.quiet)
		.frame(maxWidth: .infinity, alignment: .leading)
		.fileImporter(isPresented: $isChoosing, allowedContentTypes: [.item], allowsMultipleSelection: true) { chosen in
			let files = ((try? chosen.get()) ?? []).map(ChosenFile.init)
			isUnreadable = files.contains { $0 == nil }
			for file in files.compactMap(\.self) {
				model.add(EntryFile(id: UUID().uuidString, name: file.name, size: file.size, chosen: file), to: \.files)
			}
		}
		if isUnreadable { Problem(.errorFileUnreadable) }
	}

	@ViewBuilder private var ofKind: some View {
		switch model.draft.category {
		case .login:
			line(.text(.codeKey), .itemStepCode, .lucideSmartphone)
			Button { model.add(Website(), to: \.websites) } label: { Label { Text(.formAnotherWebsite) } icon: { Image(.lucideGlobe) } }
		case .creditCard: line(.text(.billingAddress), .itemValueBillingAddress, .lucideHouse)
		case .identity:
			line(.text(.middleName), .formMiddleName, .lucideUserRound)
			line(.text(.dateOfBirth), .itemValueBirthday, .lucideIdCard)
			line(.text(.email), .itemValueEmail, .lucideMail)
			Button { model.add(PhoneNumber.empty, to: \.phones) } label: { Label { Text(.itemValuePhone) } icon: { Image(.lucidePhone) } }
			Button { model.add(Address.empty, to: \.addresses) } label: { Label { Text(.itemValueAnotherAddress) } icon: { Image(.lucideHouse) } }
			line(.text(.identityCard), .itemValueIdCard, .lucideIdCard)
			line(.text(.passport), .itemValuePassport, .lucideIdCard)
			line(.text(.license), .itemValueLicense, .lucideIdCard)
			line(.text(.ssn), .itemValueSsn, .lucideIdCard)
		case .authenticator: line(.text(.codeIssuer), .itemValueIssuer, .lucideGlobe)
		case .secureNote: EmptyView()
		}
	}

	@ViewBuilder private func line(_ line: OptionalLine, _ label: LocalizedStringResource, _ sign: ImageResource) -> some View {
		if !model.draft.lines.contains(line) {
			Button { model.add(line) } label: { Label { Text(label) } icon: { Image(sign) } }
		}
	}
}

/// The tags of an Item. New ones are made by writing them.
struct TagsLine: View {
	let model: EntryModel
	let known: [TagLook]
	@State private var isChoosing = false
	@Environment(\.look) private var look

	var body: some View {
		if model.draft.lines.contains(.tags) {
			EntryLine(label: .tags, onRemove: { model.remove(.tags) }) {
				ScrollView(.horizontal) {
					HStack(spacing: 6) {
						ForEach(model.draft.tags, id: \.self) { tag in
							Button { model.change { $0.tags.removeAll { $0 == tag } } } label: {
								HStack(spacing: 6) {
									TagDot(color: known.first { $0.name == tag }?.color ?? 0)
									Text(verbatim: tag).writing(.small)
									Sign(.lucideX, size: 12).foregroundStyle(look.inkQuiet)
								}
								.padding(.horizontal, 10)
								.frame(minHeight: 32)
								.background(look.quiet, in: .capsule)
								.frame(minHeight: 44)
								.contentShape(.rect)
							}
							.buttonStyle(PressedStyle())
							.accessibilityLabel(Text(.tagRemove(tag: tag)))
						}
						Button { isChoosing = true } label: { Label { Text(.tag) } icon: { Sign(.lucidePlus, size: 14) } }.bitteryButton(.quiet)
					}
				}
				.scrollIndicators(.hidden)
			}
			.sheet(isPresented: $isChoosing) { TagChooser(model: model, known: known) }
			.onAppear { if model.draft.tags.isEmpty { isChoosing = true } }
		}
	}
}

private struct TagChooser: View {
	let model: EntryModel
	let known: [TagLook]
	@State private var query = ""
	@Environment(\.dismiss) private var dismiss

	var body: some View {
		NavigationStack {
			List {
				if !written.isEmpty, !all.contains(where: { $0.compare(written, options: .caseInsensitive) == .orderedSame }) {
					Button { toggle(written) } label: {
						Label { Text(.tagNew(tag: written)).writing(.row) } icon: { Sign(.lucidePlus, size: 16) }.frame(minHeight: 44)
					}
				}
				ForEach(found, id: \.self) { tag in
					Button { toggle(tag) } label: {
						HStack(spacing: 10) {
							TagDot(color: known.first { $0.name == tag }?.color ?? 0)
							Text(verbatim: tag).writing(.row)
							Spacer()
							if model.draft.tags.contains(tag) { Sign(.lucideCheck, size: 16) }
						}
						.frame(minHeight: 44)
						.contentShape(.rect)
					}
					.accessibilityAddTraits(model.draft.tags.contains(tag) ? .isSelected : [])
				}
			}
			.listStyle(.plain)
			.scrollContentBackground(.hidden)
			.searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: Text(.tagFindOrMake))
			.navigationTitle(Text(.tags))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar { ToolbarItem(placement: .confirmationAction) { Button { dismiss() } label: { Text(.uiApply) } } }
		}
		.presentationDetents([.medium, .large])
		.sheetGround()
		.bitteryLook()
	}

	private var written: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
	private var all: [String] { model.draft.tags.filter { tag in !known.contains { $0.name == tag } } + known.map(\.name) }
	private var found: [String] { written.isEmpty ? all : all.filter { $0.localizedStandardContains(written) } }

	private func toggle(_ tag: String) {
		model.change { draft in
			if draft.tags.contains(tag) { draft.tags.removeAll { $0 == tag } } else { draft.tags.append(tag) }
		}
		query = ""
	}
}
