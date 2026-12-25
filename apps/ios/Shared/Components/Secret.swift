import SwiftUI

/// Digits and symbols each have a colour, so that nobody takes an l for a 1.
struct ShownSecret: View {
	let text: String
	var writing: Writing = .secret
	@Environment(\.look) private var look

	var body: some View {
		Text(colored).writing(writing).speechSpellsOutCharacters().privacySensitive()
	}

	private var colored: AttributedString {
		text.reduce(into: AttributedString()) { all, sign in
			var one = AttributedString(String(sign))
			if sign.isNumber { one.foregroundColor = look.brand }
			else if !sign.isLetter, !sign.isWhitespace { one.foregroundColor = look.symbol }
			all.append(one)
		}
	}
}

/// Always as many dots, whatever is behind them: their number would tell how long it is.
struct HiddenSecret: View {
	var isBig = false
	/// Only for what always has as many signs, like a security code.
	var length: Int?
	/// The last four digits of a card, which everybody may see.
	var end: String?
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: isBig ? 8 : 5) {
			ForEach(0..<(end == nil ? length ?? 8 : 4), id: \.self) { _ in
				Circle().fill(isBig ? look.ink : look.inkSoft).frame(width: isBig ? 9 : 5, height: isBig ? 9 : 5)
			}
			if let end { Text(verbatim: end).writing(.lead.with { ($0.isMono, $0.weight) = (true, 500) }).padding(.leading, 8) }
		}
		.frame(minHeight: 24)
		.accessibilityElement()
		.accessibilityLabel(Text(end.map { .uiEndsIn(end: $0) } ?? .uiHidden))
	}
}
