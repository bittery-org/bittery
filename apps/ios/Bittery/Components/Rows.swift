import SwiftUI

/// Twelve grey rows exactly where the real ones will be. They only start to pulse if it takes a while.
struct LoadingRows: View {
	private static let widths: [CGFloat] = [34, 52, 28, 42, 58, 32, 46, 38, 50, 30, 44, 36]
	@Environment(\.look) private var look
	@Environment(\.accessibilityReduceMotion) private var isCalm
	@State private var pulses = false

	var body: some View {
		VStack(spacing: 0) {
			ForEach(Array(Self.widths.enumerated()), id: \.offset) { index, width in
				HStack(spacing: Sizes.spacingMid) {
					RoundedRectangle.mark(Sizes.spacingTile).fill(look.quiet)
						.frame(width: Sizes.spacingTile, height: Sizes.spacingTile)
					ShareOfWidth(percent: width).frame(height: 7).foregroundStyle(look.quietStrong)
				}
				.padding(.horizontal, Sizes.spacingInset)
				.frame(height: Sizes.spacingRow)
				.overlay(alignment: .top) { if index > 0 { RowLine() } }
			}
		}
		.opacity(pulses ? 0.45 : 1)
		.animation(isCalm ? nil : .easeInOut(duration: 1.1).delay(0.2).repeatForever(), value: pulses)
		.onAppear { pulses = !isCalm }
		.accessibilityElement()
		.accessibilityLabel(Text(.itemsLoading))
	}
}

/// A bar over a part of the width that is there.
private struct ShareOfWidth: Shape {
	let percent: CGFloat

	func path(in rect: CGRect) -> Path {
		Capsule().path(in: CGRect(x: 0, y: 0, width: rect.width * percent / 100, height: rect.height))
	}
}

/// The line between two rows. It begins below the words, not below the picture.
struct RowLine: View {
	@Environment(\.look) private var look

	var body: some View {
		look.line.frame(height: 1)
			.padding(.leading, Sizes.spacingInset + Sizes.spacingTile + Sizes.spacingMid)
			.padding(.trailing, Sizes.spacingInset)
	}
}
