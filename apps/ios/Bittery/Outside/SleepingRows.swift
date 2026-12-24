import SwiftUI

/// The list, asleep. These widths are invented and the same for everybody: neither how many Items somebody
/// has nor how long their names are may show on a locked screen.
struct SleepingRows: View {
	private static let widths: [CGFloat] = [34, 52, 41, 62, 29, 48, 37, 56, 44, 31, 58, 39]
	@Environment(\.look) private var look

	var body: some View {
		GeometryReader { place in
			VStack(alignment: .leading, spacing: 0) {
				ForEach(Self.widths, id: \.self) { width in
					HStack(spacing: Sizes.spacingMid) {
						RoundedRectangle.mark(Sizes.spacingTile).fill(look.ink.opacity(0.06))
							.frame(width: Sizes.spacingTile, height: Sizes.spacingTile)
						Dots(percent: width).fill(look.ink.opacity(0.3)).frame(height: 4)
					}
					.padding(.horizontal, Sizes.spacingInset)
					.frame(height: Sizes.spacingRow)
				}
			}
			.frame(height: place.size.height, alignment: .top)
			.clipped()
			.mask {
				LinearGradient(
					stops: [
						.init(color: .clear, location: 0),
						.init(color: .black, location: min(0.9, 80 / max(1, place.size.height))),
						.init(color: .clear, location: 0.92),
					],
					startPoint: .top, endPoint: .bottom)
			}
		}
		.accessibilityHidden(true)
	}
}

/// Writing that nobody can read, in whole dots.
private struct Dots: Shape {
	let percent: CGFloat

	func path(in rect: CGRect) -> Path {
		var path = Path()
		for x in stride(from: 0, to: rect.width * percent / 100 - 8, by: 8) {
			path.addEllipse(in: CGRect(x: x, y: rect.midY - 1.9, width: 3.8, height: 3.8))
		}
		return path
	}
}
