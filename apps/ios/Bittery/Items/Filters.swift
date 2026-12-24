import SwiftUI

/// The ways into the list: all of it, the favourites, one Vault, one tag.
struct Filters: View {
	var body: some View {
		ScrollView(.horizontal) {
			HStack(spacing: 4) {
				Filter(text: .all, isChosen: true)
				Filter(text: .favorites)
				Filter(text: .vault, opens: true)
				Filter(text: .tag, opens: true)
			}
			.padding(.horizontal, 16)
		}
		.scrollIndicators(.hidden)
		.scrollClipDisabled()
		// A filter is higher to the finger than it looks.
		.padding(.vertical, -4)
	}
}

private struct Filter: View {
	let text: LocalizedStringResource
	var isChosen = false
	var opens = false
	@Environment(\.look) private var look

	var body: some View {
		Button {} label: {
			HStack(spacing: 6) {
				Text(text).writing(isChosen ? .small.medium : .small.quiet).lineLimit(1)
				if opens { Sign(.lucideChevronDown, size: 14) }
			}
			.foregroundStyle(isChosen ? look.ink : look.inkSoft)
			.padding(.horizontal, 12)
			.frame(minHeight: 36)
			.background { if isChosen { Color.clear.surface(.capsule, look.key, look.shadowKey) } }
			.frame(minHeight: 44)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		.accessibilityAddTraits(isChosen ? .isSelected : [])
	}
}
