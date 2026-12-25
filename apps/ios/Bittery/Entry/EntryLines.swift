import SwiftUI

/// The ground of one line: what it is called, and below it what somebody writes.
struct EntryLine<Content: View>: View {
	let label: LocalizedStringResource
	var hint: LocalizedStringResource?
	var error: LocalizedStringResource?
	/// Nothing for a line that every Item of its kind has.
	var onRemove: (() -> Void)?
	@ViewBuilder let content: () -> Content
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 6) {
			HStack(spacing: 2) {
				VStack(alignment: .leading, spacing: 0) {
					Text(label).writing(.tiny.with { $0.lineHeight = 1.25 }).foregroundStyle(look.inkQuiet).accessibilityHidden(true)
					content()
				}
				.padding(.horizontal, 16)
				.padding(.vertical, 7)
				.frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
				.surface(.inner, look.well, layers)
				if let onRemove {
					Button(action: onRemove) {
						Sign(.lucideCircleMinus).foregroundStyle(look.inkQuiet).frame(width: 44, height: 44).contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
					.accessibilityLabel(Text(.formRemove(name: String(localized: label))))
					.padding(.trailing, -10)
				}
			}
			if let error { Problem(error).padding(.horizontal, 16) }
			else if let hint { Text(hint).writing(.tiny).foregroundStyle(look.inkQuiet).padding(.horizontal, 16) }
		}
	}

	private var layers: [Layer] {
		error == nil ? look.shadowWell : [Layer(isInner: true, x: 0, y: 0, blur: 0, spread: 1.5, color: look.dangerInk)]
	}
}

/// Stands where something was that goes when the form is saved. Until then somebody can bring it back.
struct GoneLine: View {
	let label: LocalizedStringResource
	let onBringBack: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 12) {
			VStack(alignment: .leading, spacing: 0) {
				Text(label).writing(.small).strikethrough()
				Text(.formGoesWhenSaved).writing(.tiny)
			}
			.foregroundStyle(look.inkQuiet)
			Spacer(minLength: 0)
			Button(action: onBringBack) { Text(.formBringBack) }.bitteryButton()
		}
		.padding(.leading, 16)
		.padding(.trailing, 6)
		.frame(minHeight: 56)
		.surface(.inner, look.quiet)
	}
}

/// One text of the Item, in its line.
struct TextLine: View {
	let model: EntryModel
	let name: TextName
	let label: LocalizedStringResource
	var placeholder: LocalizedStringResource?
	var hint: LocalizedStringResource?
	var isOptional = false
	/// A secret that is there already is hidden. Whoever writes one down wants to see it.
	var isSecret = false
	var isLong = false
	var isMono = false
	/// Puts signs in while somebody writes: the text, and what was there before.
	var format: ((String, String) -> String)?

	var body: some View {
		if isOptional, !model.draft.lines.contains(.text(name)) {
			EmptyView()
		} else if model.draft.removed.contains(name.rawValue) {
			GoneLine(label: label) { model.bringBack(name.rawValue) }
		} else {
			EntryLine(
				label: label, hint: hint, error: model.wrong == name ? name.problem : nil,
				onRemove: isOptional ? { model.remove(.text(name)) } : nil
			) {
				WritingField(
					text: Binding { model.draft[name] } set: { model.write(name, format?($0, model.draft[name]) ?? $0) },
					label: label, placeholder: placeholder, isSecret: isSecret, isLong: isLong, isMono: isMono || isSecret,
					takesFocus: model.fresh == name.rawValue)
			}
		}
	}
}

struct WritingField: View {
	@Binding var text: String
	let label: LocalizedStringResource
	var placeholder: LocalizedStringResource?
	var isSecret = false
	var isLong = false
	var isMono = false
	var takesFocus = false
	/// An import can bring several lines where a form has one. A field for one line would run them together.
	@State private var hadLines: Bool?
	@State private var isShown = false
	@FocusState private var isFocused: Bool
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		let isLong = isLong || (hadLines ?? text.contains("\n"))
		HStack(spacing: 0) {
			Group {
				if isSecret, isLong, !isShown || isCaptured {
					// Nobody writes into several lines that they cannot see.
					HStack { HiddenSecret(); Spacer(minLength: 0) }
				} else if isSecret, !isShown || isCaptured {
					SecureField(text: $text, prompt: prompt) { Text(label) }.masterPassword()
				} else {
					TextField(text: $text, prompt: prompt, axis: isLong ? .vertical : .horizontal) { Text(label) }
						.lineLimit(isLong ? (self.isLong ? 3 : 1)...12 : 1...1)
				}
			}
			// Only what somebody has written is a secret. What to write is a sentence.
			.writing(isMono && !text.isEmpty ? .secret : .row)
			.privacySensitive(isSecret)
			// iOS must not change a letter of a password, and must not learn it.
			.modifier(Exact(isOn: isMono))
			// A note can hold a secret too, and iOS learns words only where it corrects them.
			.autocorrectionDisabled()
			.focused($isFocused)
			.accessibilityLabel(Text(label))
			.frame(minHeight: 28)
			if isSecret {
				Button { isShown.toggle() } label: {
					Sign(isShown ? .lucideEyeOff : .lucideEye).foregroundStyle(look.inkSoft).frame(width: 44, height: 32).contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
				.accessibilityLabel(Text(isShown ? .uiHide : .uiShow))
			}
		}
		.onAppear {
			if hadLines == nil { hadLines = text.contains("\n") }
			if takesFocus { isFocused = true }
		}
	}

	private var prompt: Text { placeholder.map { Text($0).foregroundStyle(look.inkQuiet) } ?? Text(verbatim: "") }
}

private struct Exact: ViewModifier {
	let isOn: Bool

	func body(content: Content) -> some View {
		if isOn { content.textInputAutocapitalization(.never).autocorrectionDisabled() } else { content }
	}
}

extension TextName {
	fileprivate var problem: LocalizedStringResource? {
		switch self {
		case .title: .formProblemTitle
		case .cardNumber: .formProblemCardNumber
		case .expiryDate: .formProblemExpiry
		case .dateOfBirth: .formProblemBirthday
		case .codeKey: .formProblemKey
		default: nil
		}
	}
}
