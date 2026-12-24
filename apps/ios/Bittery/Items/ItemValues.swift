import SwiftUI

/// Everything else in the open Item: what it is called above what it says.
struct ItemValues: View {
	let item: OpenedItem
	let model: OpenItemModel
	let isShown: Bool
	@State private var showsEarlier = false
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		let values = item.content.data.values
		VStack(alignment: .leading, spacing: 0) {
			if let notes = item.content.data.notes, !notes.isEmpty {
				line(.itemValueNote) {
					if isCaptured { HiddenSecret() } else { Text(verbatim: notes).writing(.value).textSelection(.enabled) }
				}
			}
			ForEach(values) { value in
				ValueLine(
					itemId: item.listed.itemId, value: value, isShown: isShown,
					onToggle: value.id == toggled(values) ? { model.isShown.toggle() } : nil)
			}
			if case .login(let login) = item.content.data {
				if !login.passkeys.isEmpty {
					line(.itemValuePasskey) {
						ForEach(login.passkeys, id: \.credentialId) { passkey in
							HStack(spacing: 8) {
								Text(verbatim: passkey.rpName.isEmpty ? passkey.rpId : passkey.rpName).writing(.value)
								Text(verbatim: passkey.userName).writing(.small).foregroundStyle(look.inkQuiet)
							}
						}
					}
				}
			}
			if !item.content.attachments.isEmpty {
				line(item.content.attachments.count == 1 ? .itemValueFile : .itemValueFiles) {
					ForEach(item.content.attachments, id: \.attachmentId) { file in
						HStack(spacing: 8) {
							Text(verbatim: file.name).writing(.value)
							Text(verbatim: Int64(file.fileSize).formatted(.byteCount(style: .memory))).writing(.small).foregroundStyle(look.inkQuiet)
						}
					}
				}
			}
			if case .login(let login) = item.content.data, !login.passwordHistory.isEmpty { earlier(login.passwordHistory) }
		}
		// Lines stand between the values, and the first one has none above it.
		.padding(.top, -1)
		.clipShape(Rectangle().inset(by: 0).offset(y: 1))
	}

	/// The word for showing stands at the first secret, unless there is one above already.
	private func toggled(_ values: [ItemValue]) -> String? {
		item.listed.steps.contains { $0.isSecret && $0 != .code && $0 != .note } ? nil : values.first(where: \.isSecret)?.id
	}

	private func line(
		_ label: LocalizedStringResource, @ViewBuilder content: () -> some View
	) -> some View {
		VStack(alignment: .leading, spacing: 2) {
			Text(label).writing(.tiny).foregroundStyle(look.inkQuiet)
			content()
		}
		.padding(.vertical, 10)
		.frame(maxWidth: .infinity, minHeight: 60, alignment: .leading)
		.overlay(alignment: .top) { look.line.frame(height: 1) }
		.padding(.leading, 16)
		.accessibilityElement(children: .combine)
	}

	private func earlier(_ passwords: [PasswordHistoryEntry]) -> some View {
		line(.itemValueEarlier) {
			if showsEarlier {
				ForEach(Array(passwords.enumerated()), id: \.offset) { _, old in
					HStack {
						if isShown { ShownSecret(text: old.password) } else { HiddenSecret() }
						Spacer()
						Text(.itemEarlierUntil(date: longDate(old.changedAt))).writing(.small).foregroundStyle(look.inkQuiet)
					}
					.frame(minHeight: 36)
				}
			} else {
				Button { showsEarlier = true } label: {
					Text(passwords.count == 1 ? .itemEarlierShowOne : .itemEarlierShow(count: "\(passwords.count)"))
						.writing(.value).foregroundStyle(look.inkSoft).frame(minHeight: 32).contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
			}
		}
	}
}

private struct ValueLine: View {
	let itemId: String
	let value: ItemValue
	let isShown: Bool
	let onToggle: (() -> Void)?
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look

	var body: some View {
		let name = "value.\(value.id)"
		let place = Copier.place(itemId, name)
		HStack(spacing: 8) {
			VStack(alignment: .leading, spacing: 2) {
				ValueLabel(text: value.label, place: place)
				if !value.isSecret { Text(verbatim: value.text).writing(.value) }
				else if isShown { ShownSecret(text: value.text) }
				else { HiddenSecret() }
			}
			.frame(maxWidth: .infinity, alignment: .leading)
			.accessibilityElement(children: .combine)
			if let onToggle {
				Button(action: onToggle) {
					Sign(isShown ? .lucideEyeOff : .lucideEye).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
				.accessibilityLabel(Text(isShown ? .uiHide : .uiShow))
			}
			Button { copy(name) } label: {
				CopySign(place: place).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.itemCopyStep(label: value.label)))
		}
		.padding(.vertical, 8)
		.frame(minHeight: 60)
		.overlay(alignment: .top) { look.line.frame(height: 1) }
		.padding(.leading, 16)
		.contentShape(.rect)
		.onTapGesture { copy(name) }
	}

	private func copy(_ name: String) {
		Task { await copier.copy(value.text, of: itemId, named: name, isSecret: value.isSecret) }
	}
}
