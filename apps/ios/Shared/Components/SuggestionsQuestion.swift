import SwiftUI

/// What iOS learns, before it learns it. Both answers stand side by side, and none of them is chosen.
struct SuggestionsQuestion: View {
	let onDone: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		NavigationStack {
			OutsidePage {
				PageHead(title: .autofillSuggestTitle)
				VStack(spacing: 12) {
					answer(.autofillSuggestYes, .autofillSuggestYesText(way: Biometrics.name), isOn: true)
					answer(.autofillSuggestNo, .autofillSuggestNoText, isOn: false)
				}
			}
		}
		.bitteryLook()
	}

	private func answer(_ title: LocalizedStringResource, _ text: LocalizedStringResource, isOn: Bool) -> some View {
		Button {
			Home.suggests = isOn
			onDone()
		} label: {
			VStack(alignment: .leading, spacing: 4) {
				Text(title).writing(.row.medium).foregroundStyle(look.ink)
				Text(text).writing(.small).foregroundStyle(look.inkSoft)
			}
			.multilineTextAlignment(.leading)
			.padding(16)
			.frame(maxWidth: .infinity, alignment: .leading)
			.surface(.box, look.paper, look.shadowPaper)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
	}
}
