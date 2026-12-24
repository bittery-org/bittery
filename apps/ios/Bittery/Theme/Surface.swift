import SwiftUI

extension Shape where Self == RoundedRectangle {
	/// What holds something: paper, card, dialog, menu.
	static var box: RoundedRectangle { RoundedRectangle(cornerRadius: Sizes.radiusBox) }

	/// What lies in a box: field, menu entry, a row that is pressed.
	static var inner: RoundedRectangle { RoundedRectangle(cornerRadius: Sizes.radiusIn) }

	/// The picture of an Item or a Vault, however large.
	static func mark(_ size: CGFloat) -> RoundedRectangle { RoundedRectangle(cornerRadius: size * Sizes.radiusMark) }
}

extension View {
	/// Fills the shape and gives it the light and the shadow of the layers.
	func surface(_ shape: some InsettableShape, _ ground: Ground, _ layers: [Layer] = []) -> some View {
		background { Surface(shape: shape, ground: ground, layers: layers) }
	}

	func surface(_ shape: some InsettableShape, _ color: Color, _ layers: [Layer] = []) -> some View {
		surface(shape, Ground(color), layers)
	}
}

private struct Surface<S: InsettableShape>: View {
	let shape: S
	let ground: Ground
	let layers: [Layer]

	var body: some View {
		ZStack {
			// CSS names the uppermost layer first.
			ForEach(layers.reversed().filter { !$0.isInner }, id: \.self) { layer in
				shape.inset(by: -layer.spread).fill(layer.color).soft(layer)
			}
			filling.clipShape(shape)
			ForEach(layers.reversed().filter(\.isInner), id: \.self) { layer in
				Around(shape: shape.inset(by: layer.spread)).fill(layer.color, style: FillStyle(eoFill: true))
					.soft(layer)
					.clipShape(shape)
			}
		}
		.accessibilityHidden(true)
		.allowsHitTesting(false)
	}

	/// Painted once, so that a colour one can see through keeps its strength.
	private var filling: some View {
		VStack(spacing: 0) {
			LinearGradient(colors: [ground.top, ground.bottom], startPoint: .top, endPoint: .bottom)
				.frame(height: ground.height)
			if ground.height != nil { ground.bottom }
		}
		.frame(minHeight: 0, maxHeight: .infinity, alignment: .top)
	}
}

extension View {
	fileprivate func soft(_ layer: Layer) -> some View {
		// CSS counts both sides of the edge, and SwiftUI one.
		blur(radius: layer.blur / 2).offset(x: layer.x, y: layer.y)
	}
}

/// Everything but the shape. Its shadow falls into the shape.
private struct Around<S: Shape>: Shape {
	let shape: S

	func path(in rect: CGRect) -> Path {
		var path = Path(rect.insetBy(dx: -24, dy: -24))
		path.addPath(shape.path(in: rect))
		return path
	}
}

/// The table that everything lies on, with one light above it.
struct AppGround: View {
	@Environment(\.look) private var look

	var body: some View {
		Canvas { context, size in
			context.draw(light: look.glow, width: 960, height: 352, center: CGPoint(x: size.width / 2, y: -128))
		}
		.background(look.page)
	}
}

/// The same table before the app, with a lamp where the person sits.
struct OutsideGround: View {
	@Environment(\.look) private var look

	var body: some View {
		Canvas { context, size in
			context.draw(light: look.glow, width: 992, height: 544, center: CGPoint(x: size.width / 2, y: 0))
			context.draw(light: look.lamp, width: 608, height: 320, center: CGPoint(x: size.width / 2, y: 240))
		}
		.background(look.page)
	}
}

extension GraphicsContext {
	fileprivate func draw(light color: Color, width: CGFloat, height: CGFloat, center: CGPoint) {
		var place = self
		place.translateBy(x: center.x, y: center.y)
		place.scaleBy(x: 1, y: height / width)
		place.fill(
			Path(ellipseIn: CGRect(x: -width, y: -width, width: 2 * width, height: 2 * width)),
			with: .radialGradient(
				Gradient(colors: [color, color.opacity(0)]), center: .zero, startRadius: 0, endRadius: width)
		)
	}
}
