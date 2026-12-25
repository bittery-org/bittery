import SwiftUI

/// The sign for a name that Core knows.
func vaultSign(_ icon: String?) -> ImageResource {
	switch icon {
	case "person", "lock": .lucideUserRound
	case "heart": .lucideHeart
	case "house": .lucideHouse
	case "hammer": .lucideHammer
	case "school": .lucideGraduationCap
	case "briefcase": .lucideBriefcase
	case "key": .lucideKeyRound
	case "shield": .lucideShield
	case "car": .lucideCar
	case "piggy_bank": .lucidePiggyBank
	case "plane": .lucidePlane
	case "music": .lucideMusic
	case "games": .lucideGamepad2
	case "leaf": .lucideLeaf
	case "square_terminal": .lucideSquareTerminal
	default: .lucideFolder
	}
}

/// The face of a Vault on a tile: its own picture, or its sign in its colour.
struct VaultTile: View {
	let look: VaultLook
	var imageUrl: String?
	/// One that is not sent yet.
	var own: UIImage?
	var size: CGFloat = 40
	@State private var loaded: UIImage?
	@Environment(\.look) private var theme
	@Environment(\.pictures) private var pictures

	var body: some View {
		let color = theme.color(of: look.color)
		ZStack {
			if let picture = own ?? loaded { Image(uiImage: picture).resizable().scaledToFill() }
			else { Sign(vaultSign(look.icon), size: size / 2).foregroundStyle(color) }
		}
		.frame(width: size, height: size)
		.clipShape(.mark(size))
		.background {
			Color.clear.surface(
				RoundedRectangle.mark(size),
				Ground(top: theme.page.mix(with: color, by: 0.26), bottom: theme.page.mix(with: color, by: 0.18)), theme.shadowTile)
		}
		.accessibilityHidden(true)
		.task(id: imageUrl) { loaded = if let imageUrl { await pictures?.vault(imageUrl) } else { nil } }
	}
}
