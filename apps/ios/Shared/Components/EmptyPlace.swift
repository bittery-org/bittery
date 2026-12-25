import SwiftUI

/// What stands where a list would be: a sign, a sentence or two, and what somebody can do.
struct EmptyPlace<Actions: View>: View {
	let sign: ImageResource
	let title: LocalizedStringResource
	var text: LocalizedStringResource?
	@ViewBuilder var actions: () -> Actions
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 0) {
			Sign(sign, size: 24).foregroundStyle(look.inkSoft).frame(width: 52, height: 52)
				.surface(RoundedRectangle.mark(52), look.key, look.shadowKey)
				.padding(.bottom, 16)
			Text(title).writing(.lead).accessibilityAddTraits(.isHeader)
			if let text { Text(text).writing(.row).foregroundStyle(look.inkSoft).padding(.top, 6) }
			actions().padding(.top, 20)
		}
		.multilineTextAlignment(.center)
		.frame(maxWidth: 360)
		.padding(.horizontal, 28)
		.padding(.vertical, 56)
		.frame(maxWidth: .infinity)
	}
}

extension EmptyPlace where Actions == EmptyView {
	init(sign: ImageResource, title: LocalizedStringResource, text: LocalizedStringResource? = nil) {
		self.init(sign: sign, title: title, text: text) { EmptyView() }
	}
}
