import SwiftUI

/// A file in the form. A new one is only on this Device until the form is saved.
struct EntryFile: Identifiable, Hashable {
	let id: String
	var name: String
	let size: Int
	var chosen: ChosenFile?

	static func == (one: Self, other: Self) -> Bool { one.id == other.id && one.name == other.name }
	func hash(into hasher: inout Hasher) { hasher.combine(id) }
}

/// The files of an Item. What somebody does with them happens when the form is saved.
struct FileLines: View {
	let model: EntryModel
	@State private var naming: String?
	@Environment(\.look) private var look

	var body: some View {
		if !model.draft.files.isEmpty {
			EntryLine(label: model.draft.files.count == 1 ? .itemValueFile : .itemValueFiles) {
				VStack(spacing: 0) { ForEach(model.draft.files) { file in line(file) } }
			}
		}
	}

	private func line(_ file: EntryFile) -> some View {
		let isRemoved = model.draft.removed.contains(file.id)
		return HStack(spacing: 0) {
			if naming == file.id, !isRemoved {
				WritingField(text: name(of: file), label: .formFileName, takesFocus: true).onSubmit { naming = nil }
			} else {
				VStack(alignment: .leading, spacing: 0) {
					Text(verbatim: file.name).writing(.row).strikethrough(isRemoved).foregroundStyle(isRemoved ? look.inkQuiet : look.ink)
					Group { if isRemoved { Text(.formGoesWhenSaved) } else { Text(verbatim: fileSize(file.size)) } }
						.writing(.small).foregroundStyle(look.inkQuiet)
				}
				Spacer(minLength: 8)
			}
			if isRemoved {
				Button { model.bringBack(file.id) } label: { Text(.formBringBack) }.bitteryButton()
			} else {
				if naming != file.id { sign(.lucidePencil, .formFileRename(name: file.name)) { naming = file.id } }
				sign(.lucideCircleMinus, .formRemove(name: file.name)) { model.remove(file, from: \.files, isEmpty: file.chosen != nil) }
			}
		}
		.frame(minHeight: 48)
	}

	private func sign(_ sign: ImageResource, _ label: LocalizedStringResource, _ action: @escaping () -> Void) -> some View {
		Button(action: action) { Sign(sign).foregroundStyle(look.inkQuiet).frame(width: 40, height: 44).contentShape(.rect) }
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(label))
	}

	private func name(of file: EntryFile) -> Binding<String> {
		Binding {
			model.draft.files.first { $0.id == file.id }?.name ?? ""
		} set: { name in
			model.change { draft in if let index = draft.files.firstIndex(where: { $0.id == file.id }) { draft.files[index].name = name } }
		}
	}
}

/// Bittery locked before these had arrived, or before somebody had saved them.
struct FilesMissing: View {
	let model: EntryModel
	@State private var isChoosing = false
	@State private var isUnreadable = false
	@Environment(\.look) private var look

	var body: some View {
		let names = model.missing
		VStack(alignment: .leading, spacing: 10) {
			Text(names.count == 1 ? .formFileMissing(name: names[0]) : .formFilesMissing(names: names.formatted(.list(type: .and))))
				.writing(.row).foregroundStyle(look.inkSoft)
			Button { isChoosing = true } label: { Label { Text(.formFilesAgain) } icon: { Sign(.lucidePaperclip, size: 16) } }.bitteryButton()
				.choosesFiles($isChoosing, for: model, isUnreadable: $isUnreadable)
			if isUnreadable { Problem(.errorFileUnreadable) }
		}
		.frame(maxWidth: .infinity, alignment: .leading)
	}
}

extension View {
	/// They are only read once the form is saved.
	func choosesFiles(_ isChoosing: Binding<Bool>, for model: EntryModel, isUnreadable: Binding<Bool>) -> some View {
		fileImporter(isPresented: isChoosing, allowedContentTypes: [.item], allowsMultipleSelection: true) { chosen in
			let files = ((try? chosen.get()) ?? []).map(ChosenFile.init)
			isUnreadable.wrappedValue = files.contains { $0 == nil }
			for file in files.compactMap(\.self) {
				model.add(EntryFile(id: UUID().uuidString, name: file.name, size: file.size, chosen: file), to: \.files)
			}
		}
	}
}

/// In place of the form, once the Item is saved and a file of it is not.
struct FilesLeftPage: View {
	let left: FilesLeft
	let title: String
	let isSending: Bool
	let onSend: () -> Void
	let onLeave: () -> Void
	@State private var asks = false
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 16) {
			Text(left.files.count == 1 ? .filesLeftTitle(title: title) : .filesLeftTitleMany(title: title, count: "\(left.files.count)"))
				.writing(.title).accessibilityAddTraits(.isHeader)
			Text(left.problem).writing(.row).foregroundStyle(look.inkSoft)
			ForEach(left.files) { Text(verbatim: $0.name).writing(.row.medium) }
			Button(action: onSend) { Text(.filesLeftAgain) }.bitteryButton(.main, .wide, busy: isSending ? .filesLeftSending : nil)
			Button { asks = true } label: { Text(.filesLeftWithout) }.bitteryButton(.quiet, .wide).disabled(isSending)
			Spacer(minLength: 0)
		}
		.padding(20)
		.confirmationDialog(Text(.filesLeftLeaveTitle), isPresented: $asks, titleVisibility: .visible) {
			Button(role: .destructive, action: onLeave) { Text(.filesLeftWithout) }
		} message: { Text(.filesLeftLeaveText) }
	}
}
