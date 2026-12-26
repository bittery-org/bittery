import SwiftUI

/// One line to write in, with its name inside.
struct Field: View {
	let label: LocalizedStringResource
	@Binding var text: String
	var placeholder: LocalizedStringResource?
	var hint: LocalizedStringResource?
	/// Stands in place of the hint. Whoever checks takes it away as soon as somebody writes.
	var error: LocalizedStringResource?
	var isSecret = false
	var writing: Writing = .row
	/// Somebody records the screen. What is written stays there, and nobody sees it.
	var isHidden = false
	@FocusState private var isFocused: Bool
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 6) {
			VStack(alignment: .leading, spacing: 0) {
				Text(label).writing(.tiny.with { $0.lineHeight = 1.25 }).foregroundStyle(look.inkQuiet)
					.accessibilityHidden(true)
				Group {
					if isSecret { SecureField(text: $text, prompt: prompt) { Text(label) }.masterPassword() }
					else { TextField(text: $text, prompt: prompt) { Text(label) } }
				}
				.writing(writing)
				.opacity(isHidden ? 0 : 1)
				.overlay(alignment: .leading) { if isHidden { Text(verbatim: "••••••••").writing(writing).accessibilityHidden(true) } }
				.focused($isFocused)
				.accessibilityLabel(Text(label))
				.accessibilityHint((error ?? hint).map { Text($0) } ?? Text(verbatim: ""))
			}
			.padding(.horizontal, 16)
			.padding(.vertical, 7)
			.frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
			.surface(.inner, look.well, layers)
			.contentShape(.rect)
			.onTapGesture { isFocused = true }
			if let error { Problem(error).padding(.horizontal, 16) }
			else if let hint { Text(hint).writing(.tiny).foregroundStyle(look.inkQuiet).padding(.horizontal, 16) }
		}
	}

	/// Without one, iOS would write the name of the field into it once more.
	private var prompt: Text {
		placeholder.map { Text($0).foregroundStyle(look.inkQuiet) } ?? Text(verbatim: "")
	}

	private var layers: [Layer] {
		guard error != nil || isFocused else { return look.shadowWell }
		let edge = error == nil ? look.brand : look.dangerInk
		return [Layer(isInner: true, x: 0, y: 0, blur: 0, spread: 1.5, color: edge)]
	}
}

extension View {
	/// Keeps the password manager of the system away: it shall neither offer something here nor keep it. For a
	/// field with this type iOS does neither, and without a type it guesses.
	func masterPassword() -> some View { textContentType(.oneTimeCode) }
}

/// What went wrong, where it went wrong. VoiceOver reads it as soon as it is there.
struct Problem: View {
	let text: LocalizedStringResource
	@Environment(\.look) private var look

	init(_ text: LocalizedStringResource) { self.text = text }

	var body: some View {
		HStack(alignment: .firstTextBaseline, spacing: 6) {
			Sign(.lucideCircleAlert, size: 14).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 2 }
			Text(text).writing(.tiny)
		}
		.foregroundStyle(look.dangerInk)
		.accessibilityElement(children: .combine)
		.onChange(of: text, initial: true) { AccessibilityNotification.Announcement(String(localized: text)).post() }
	}
}
