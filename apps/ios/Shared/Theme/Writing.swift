import SwiftUI

/// How something is written: the sizes of `tokens.css`, each with its usual weight.
struct Writing: Hashable, Sendable {
	var size: CGFloat
	var weight: CGFloat = 400
	/// In parts of the size, as CSS counts it.
	var tracking: CGFloat = -0.006
	var lineHeight: CGFloat = 1.45
	var isMono = false
	/// Numbers that run keep their place.
	var isTabular = false

	static let mark = Writing(size: Sizes.textMark, weight: 600, tracking: 0)
	static let tiny = Writing(size: Sizes.textTiny)
	static let small = Writing(size: Sizes.textSmall)
	static let row = Writing(size: Sizes.textRow)
	static let value = Writing(size: Sizes.textValue)
	static let lead = Writing(size: Sizes.textLead, weight: 600, tracking: Sizes.trackingLead)
	static let big = Writing(size: Sizes.textBig, weight: 600, tracking: Sizes.trackingTitle)
	static let title = Writing(size: Sizes.textTitle, weight: 600, tracking: Sizes.trackingTitle, lineHeight: 28 / 24)
	static let hero = Writing(size: Sizes.textHero, weight: 600, tracking: Sizes.trackingHero, lineHeight: 1.2)
	static let secret = Writing(size: Sizes.textRow, tracking: 0, isMono: true)

	var quiet: Writing { with { $0.weight = Sizes.weightQuiet } }
	var medium: Writing { with { $0.weight = 500 } }
	var strong: Writing { with { $0.weight = Sizes.weightStrong } }
	var tabular: Writing { with { $0.isTabular = true } }

	/// Only the letters. Whatever is a line of its own takes `writing(_:)`, which gives it its height as well.
	@MainActor func font(_ typeSize: DynamicTypeSize) -> Font { Font(Fonts.font(self, typeSize) as CTFont) }

	/// The same for a text of UIKit.
	@MainActor func attributes(_ typeSize: DynamicTypeSize, _ color: UIColor) -> [NSAttributedString.Key: Any] {
		let font = Fonts.font(self, typeSize)
		let lines = NSMutableParagraphStyle()
		lines.lineSpacing = max(0, font.pointSize * lineHeight - font.lineHeight)
		return [.font: font, .foregroundColor: color, .kern: font.pointSize * tracking, .paragraphStyle: lines]
	}

	func with(_ change: (inout Writing) -> Void) -> Writing {
		var changed = self
		change(&changed)
		return changed
	}
}

/// The titles of the system bars are written in the letters of Bittery, too.
@MainActor
func writeBars() {
	let typeSize = DynamicTypeSize.large
	let bar = UINavigationBar.appearance()
	bar.titleTextAttributes = [.font: Fonts.font(.row.strong, typeSize)]
	bar.largeTitleTextAttributes = [.font: Fonts.font(.hero, typeSize)]
	// A number is no alarm.
	let tabs = UITabBarAppearance()
	for item in [tabs.stackedLayoutAppearance, tabs.inlineLayoutAppearance, tabs.compactInlineLayoutAppearance] {
		(item.normal.badgeBackgroundColor, item.selected.badgeBackgroundColor) = (.systemGray, .systemGray)
	}
	UITabBar.appearance().standardAppearance = tabs
	// The bar at the top of an iPad does not read the appearance.
	UITabBarItem.appearance().badgeColor = .systemGray
	UITabBarItem.appearance().setTitleTextAttributes([.font: Fonts.font(.tiny.medium.with { $0.size = 10.5 }, typeSize)], for: .normal)
}

extension View {
	/// Follows Dynamic Type. `upTo` is for words that have a fixed place, and then they stop there.
	func writing(_ writing: Writing, upTo limit: DynamicTypeSize = .accessibility5) -> some View {
		modifier(Written(writing: writing, limit: limit))
	}
}

private struct Written: ViewModifier {
	let writing: Writing
	let limit: DynamicTypeSize
	@Environment(\.dynamicTypeSize) private var typeSize

	func body(content: Content) -> some View {
		let font = Fonts.font(writing, min(typeSize, limit))
		// A browser puts half of the extra room above a line and half below it.
		let room = max(0, font.pointSize * writing.lineHeight - font.lineHeight)
		content
			.font(Font(font as CTFont))
			.tracking(font.pointSize * writing.tracking)
			.lineSpacing(room)
			.padding(.vertical, room / 2)
	}
}

@MainActor
private enum Fonts {
	private struct Key: Hashable {
		let writing: Writing
		let typeSize: DynamicTypeSize
	}

	private static var made: [Key: UIFont] = [:]

	static func font(_ writing: Writing, _ typeSize: DynamicTypeSize) -> UIFont {
		let key = Key(writing: writing, typeSize: typeSize)
		if let font = made[key] { return font }
		let traits = UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory(typeSize))
		// Large writing grows more slowly, as everywhere in iOS.
		let metrics = UIFontMetrics(forTextStyle: writing.size > Sizes.textValue ? .title2 : .body)
		let size = metrics.scaledValue(for: writing.size, compatibleWith: traits)
		let font = UIFont(descriptor: descriptor(writing, size), size: size)
		made[key] = font
		return font
	}

	private static func descriptor(_ writing: Writing, _ size: CGFloat) -> UIFontDescriptor {
		var axes = [axis("wght"): writing.weight]
		// Inter is drawn differently for large and small writing, as a browser does it by itself.
		if !writing.isMono { axes[axis("opsz")] = min(32, max(14, size)) }
		let features = (writing.isMono ? ["zero"] : ["cv05", "calt"]) + (writing.isTabular ? ["tnum"] : [])
		return UIFontDescriptor(fontAttributes: [
			.name: writing.isMono ? "GeistMono-Regular" : "InterVariable",
			UIFontDescriptor.AttributeName(rawValue: kCTFontVariationAttribute as String): axes,
			.featureSettings: features.map {
				[kCTFontOpenTypeFeatureTag as String: $0, kCTFontOpenTypeFeatureValue as String: 1] as [String: Any]
			},
		])
	}

	private static func axis(_ name: String) -> Int {
		name.utf8.reduce(0) { $0 << 8 | Int($1) }
	}
}
