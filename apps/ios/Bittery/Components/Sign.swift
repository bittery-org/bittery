import SwiftUI

/// A Lucide sign. It says nothing to VoiceOver, because whatever carries it has words of its own.
struct Sign: View {
	let picture: ImageResource
	var size: CGFloat = 18

	init(_ picture: ImageResource, size: CGFloat = 18) {
		(self.picture, self.size) = (picture, size)
	}

	var body: some View {
		Image(picture).resizable().scaledToFit().frame(width: size, height: size).accessibilityHidden(true)
	}
}

/// The name of the app, drawn once for every size.
struct Wordmark: View {
	@Environment(\.look) private var look

	var body: some View {
		Image(.wordmark).resizable().scaledToFit().frame(height: 24)
			.foregroundStyle(look.brand)
			.accessibilityLabel(Text(.mobileAppName))
	}
}
