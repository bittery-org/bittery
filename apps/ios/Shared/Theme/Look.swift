import SwiftUI

/// The notation of `tokens.css`. The result is in Display P3, as a browser shows it on the same screen.
func oklch(_ lightness: Double, _ chroma: Double, _ hue: Double, _ opacity: Double = 1) -> Color {
	let angle = hue * .pi / 180
	let (a, b) = (chroma * cos(angle), chroma * sin(angle))
	let long = pow(lightness + 0.3963377774 * a + 0.2158037573 * b, 3)
	let middle = pow(lightness - 0.1055613458 * a - 0.0638541728 * b, 3)
	let short = pow(lightness - 0.0894841775 * a - 1.2914855480 * b, 3)
	let red = 4.0767416621 * long - 3.3077115913 * middle + 0.2309699292 * short
	let green = -1.2684380046 * long + 2.6097574011 * middle - 0.3413193965 * short
	let blue = -0.0041960863 * long - 0.7034186147 * middle + 1.7076147010 * short
	func curved(_ linear: Double) -> Double {
		let value = min(1, max(0, linear))
		return value <= 0.0031308 ? 12.92 * value : 1.055 * pow(value, 1 / 2.4) - 0.055
	}
	return Color(
		.displayP3,
		red: curved(0.8224619687 * red + 0.1775380313 * green),
		green: curved(0.0331941989 * red + 0.9668058011 * green),
		blue: curved(0.0170826307 * red + 0.0723974407 * green + 0.9105199286 * blue),
		opacity: opacity
	)
}

/// One layer of a shadow, as CSS writes it.
struct Layer: Hashable, Sendable {
	let isInner: Bool
	let x: CGFloat
	let y: CGFloat
	let blur: CGFloat
	let spread: CGFloat
	let color: Color
}

/// What lies under something: a light from above that ends at `height`, or at the lower end.
struct Ground: Sendable {
	let top: Color
	let bottom: Color
	let height: CGFloat?

	init(top: Color, bottom: Color, height: CGFloat? = nil) {
		(self.top, self.bottom, self.height) = (top, bottom, height)
	}

	init(_ color: Color) {
		self.init(top: color, bottom: color)
	}
}

extension EnvironmentValues {
	/// The colours, shadows and grounds of the moment.
	@Entry var look = Look.light
}

extension View {
	/// Gives everything inside the look of the system. A sheet of paper sets `light` for itself instead.
	func bitteryLook() -> some View { modifier(SystemLook()) }
}

private struct SystemLook: ViewModifier {
	@Environment(\.colorScheme) private var scheme
	@Environment(\.dynamicTypeSize) private var typeSize

	func body(content: Content) -> some View {
		let look = scheme == .dark ? Look.dark : Look.light
		content
			.environment(\.look, look)
			.foregroundStyle(look.ink)
			.tint(look.brand)
			.font(Writing.row.font(typeSize))
			// What somebody writes here goes to no model, on this Device or elsewhere.
			.writingToolsBehavior(.disabled)
			// The keyboard learns words only where it corrects them. Names of Items, tags and Vaults are nobody's business.
			.autocorrectionDisabled()
	}
}
