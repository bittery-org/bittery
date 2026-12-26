import SwiftUI

/// The picture of an Item: the mark of its website, the sign of its kind, or its first letter.
struct ItemTile: View {
	private static let hues = [18.0, 48, 84, 150, 196, 236, 262, 330]
	let item: ListedItem
	var size: CGFloat = Sizes.spacingTile
	@State private var picture: Picture?
	@Environment(\.look) private var look
	@Environment(\.pictures) private var pictures

	private struct Wanted: Hashable {
		let website: String?
		/// Others come when somebody turns the marks on or off meanwhile.
		let from: ObjectIdentifier?
	}

	var body: some View {
		let shown = picture ?? item.website.flatMap { pictures?[$0] }
		ZStack {
			ground(shown?.look)
			if let shown { mark(shown) }
			else if let card { Image(card).resizable().scaledToFit() }
			else if let sign { Sign(sign, size: size * 0.56).foregroundStyle(oklch(look.isDark ? 0.87 : 0.38, look.isDark ? 0.008 : 0.018, 285)) }
			else { letter }
		}
		.frame(width: size, height: size)
		.clipShape(.mark(size))
		.background { Color.clear.surface(RoundedRectangle.mark(size), .clear) }
		.overlay { edge }
		.accessibilityHidden(true)
		.task(id: Wanted(website: item.website, from: pictures.map { ObjectIdentifier($0) })) {
			picture = nil
			if let website = item.website { picture = await pictures?.load(website) }
		}
	}

	private var card: ImageResource? {
		switch item.card {
		case .visa: .cardVisa
		case .mastercard: .cardMastercard
		case nil: nil
		}
	}

	private var sign: ImageResource? {
		switch item.category {
		// Without a name there is no letter yet.
		case .login: item.title.isEmpty ? .lucideGlobe : nil
		case .secureNote: .lucideFileText
		case .creditCard: .lucideCreditCard
		case .identity: .lucideIdCard
		case .authenticator: .lucideSmartphone
		}
	}

	private var letter: some View {
		Text(verbatim: item.title.trimmingCharacters(in: .whitespaces).prefix(1).uppercased())
			.writing(.row.with { ($0.weight, $0.tracking, $0.size) = (600, 0, size * 16 / 34) })
			.dynamicTypeSize(.large)
			.foregroundStyle(look.isDark ? oklch(0.96, 0.02, hue) : .white)
	}

	/// The same name has the same colour everywhere.
	private var hue: Double {
		let hash = item.title.unicodeScalars.reduce(UInt32(7)) { $0 &* 31 &+ $1.value }
		return Self.hues[Int(hash % UInt32(Self.hues.count))]
	}

	private func ground(_ picture: PictureLook?) -> LinearGradient {
		let (high, low) = look.isDark ? (0.32, 0.262) : (0.985, 0.945)
		let colors: [Color] =
			if picture == nil, sign == nil, card == nil {
				look.isDark
					? [oklch(0.46, 0.065, hue), oklch(0.375, 0.06, hue)] : [oklch(0.545, 0.09, hue), oklch(0.485, 0.09, hue)]
			} else if let picture, picture.kind == .mark {
				look.isDark
					? [oklch(high, picture.tint, picture.hue), oklch(low, picture.tint, picture.hue)]
					: [oklch(0.99, 0.005, picture.hue), oklch(0.955, 0.012, picture.hue)]
			} else {
				[oklch(high, look.isDark ? 0.009 : 0.011, 285), oklch(low, look.isDark ? 0.009 : 0.011, 285)]
			}
		return LinearGradient(colors: colors, startPoint: .top, endPoint: .bottom)
	}

	@ViewBuilder private func mark(_ picture: Picture) -> some View {
		let place = picture.look
		let image = Image(uiImage: picture.image).resizable().interpolation(.high)
			.frame(width: size * place.size, height: size * place.size)
			.position(x: size * (place.left + place.size / 2), y: size * (place.top + place.size / 2))
		switch place.kind {
		case .dark where look.isDark, .light where !look.isDark: image.colorInvert()
		case .mark where look.isDark && place.brightness > 1: image.colorMultiply(.white).brightness(min(0.3, (place.brightness - 1) * 0.15))
		case .own where look.isDark && place.isPale: image.brightness(-0.06)
		default: image
		}
	}

	private var edge: some View {
		RoundedRectangle.mark(size).strokeBorder(
			look.isDark
				? LinearGradient(colors: [.white.opacity(0.2), .white.opacity(0.08)], startPoint: .top, endPoint: .bottom)
				: LinearGradient(colors: [oklch(0.2, 0.02, 285, 0.12)], startPoint: .top, endPoint: .bottom),
			lineWidth: look.isDark ? 0.75 : 1)
	}
}
