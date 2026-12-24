import SwiftUI

/// A person by the initials of the name.
struct Avatar: View {
	let name: String
	var size: CGFloat = Sizes.spacingTile
	var writing: Writing = .mark
	var ground: Ground?
	var layers: [Layer]?
	@Environment(\.look) private var look

	var body: some View {
		Text(initials(of: name))
			// The picture has one size, so the letters in it do not grow with the text of the phone.
			.writing(writing, upTo: .large)
			.dynamicTypeSize(.large)
			.foregroundStyle(look.isDark ? oklch(0.93, 0.005, 285) : oklch(0.35, 0.015, 285))
			.frame(width: size, height: size)
			.surface(.circle, ground ?? usual, layers ?? look.shadowTile)
			.accessibilityHidden(true)
	}

	private var usual: Ground {
		look.isDark
			? Ground(top: oklch(0.36, 0.012, 285), bottom: oklch(0.29, 0.012, 285))
			: Ground(top: oklch(0.96, 0.003, 285), bottom: oklch(0.9, 0.006, 285))
	}
}

func initials(of name: String) -> String {
	let parts = name.split(whereSeparator: \.isWhitespace)
	let letters = parts.count > 1 ? parts.prefix(2).compactMap(\.first).map(String.init).joined() : String(name.prefix(2))
	return letters.uppercased()
}
