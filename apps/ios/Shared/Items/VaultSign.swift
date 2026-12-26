import SwiftUI

extension Look {
	func color(of vault: VaultColor) -> Color {
		switch vault {
		case .teal: vaultTeal
		case .blue: vaultBlue
		case .green: vaultGreen
		case .ochre: vaultOchre
		case .orange: vaultOrange
		case .red: vaultRed
		case .pink: vaultPink
		case .gray: vaultGray
		}
	}
}

/// The face of a Vault, alone in a line or on a tile.
struct VaultSign: View {
	let icon: String?
	let color: VaultColor
	var size: CGFloat = 16
	var isTile = false
	@Environment(\.look) private var look

	var body: some View {
		let color = look.color(of: color)
		if isTile {
			Sign(vaultSign(icon), size: size / 2).foregroundStyle(color)
				.frame(width: size, height: size)
				.surface(
					RoundedRectangle.mark(size),
					Ground(top: look.page.mix(with: color, by: 0.26), bottom: look.page.mix(with: color, by: 0.18)), look.shadowTile)
		} else {
			Sign(vaultSign(icon), size: size).foregroundStyle(color)
		}
	}
}

extension VaultSign {
	init(vault: VaultProjection, size: CGFloat = 16, isTile: Bool = false) { self.init(icon: vault.icon, color: vault.color, size: size, isTile: isTile) }
}

/// A tag has its colour only as a dot beside the word.
struct TagDot: View {
	let color: Int
	@Environment(\.look) private var look

	var body: some View {
		Circle().fill(look.tags[color % look.tags.count]).frame(width: 8, height: 8).accessibilityHidden(true)
	}
}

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
