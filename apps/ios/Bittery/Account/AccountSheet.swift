import SwiftUI

/// The frame of everything that somebody changes about their Account.
struct AccountSheet<Content: View>: View {
	let title: LocalizedStringResource
	/// Nothing may be left half done.
	var isBusy = false
	/// A key stands here only once, so no slip of the finger takes it away.
	var isHeld = false
	@ViewBuilder let content: () -> Content
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	var body: some View {
		NavigationStack {
			ScrollView {
				VStack(alignment: .leading, spacing: 16, content: content)
					.padding(.horizontal, 20)
					.padding(.vertical, 16)
					.frame(maxWidth: .infinity, alignment: .leading)
			}
			.scrollDismissesKeyboard(.interactively)
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(title))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { dismiss() } label: { Image(.lucideX) }.accessibilityLabel(Text(.uiClose)).disabled(isBusy)
				}
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.interactiveDismissDisabled(isBusy || isHeld)
		.showingMessages()
		.bitteryLook()
	}
}

struct Paragraph: View {
	let text: LocalizedStringResource
	/// The first words, a little stronger.
	var lead: LocalizedStringResource?
	@Environment(\.look) private var look

	init(_ text: LocalizedStringResource, lead: LocalizedStringResource? = nil) { (self.text, self.lead) = (text, lead) }

	var body: some View {
		(lead.map { Text($0).fontWeight(.medium).foregroundStyle(look.ink) + Text(verbatim: " ") + Text(text) } ?? Text(text))
			.writing(.row).foregroundStyle(look.inkSoft)
	}
}

/// All Vaults have to be there for it.
struct JourneyFirst: View {
	var body: some View { Paragraph(.travelFirst) }
}
