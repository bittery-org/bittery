import SwiftUI

/// The search and the person stand above every place.
struct PlaceFrame<Content: View>: View {
	let account: AccountStatus
	@ViewBuilder let content: () -> Content
	@State private var query = ""
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 0) {
			HStack(spacing: 12) {
				SearchField(query: $query)
				Button {} label: {
					Avatar(name: name, size: 44, writing: .small.with { $0.weight = 600 }, ground: look.lift, layers: look.shadowFloat)
				}
				.buttonStyle(PressedStyle())
				.accessibilityLabel(Text(.navAccount(name: name)))
			}
			.padding(.horizontal, 16)
			.frame(minHeight: 60)
			content()
		}
		.frame(maxHeight: .infinity, alignment: .top)
	}

	private var name: String { account.displayName }
}

extension AccountStatus {
	/// The name of the person, or the address if there is none.
	var displayName: String {
		guard let identity = displayIdentity else { return "" }
		return identity.name.isEmpty ? identity.email : identity.name
	}
}

private struct SearchField: View {
	@Binding var query: String
	@FocusState private var isFocused: Bool
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 10) {
			Sign(.lucideSearch).foregroundStyle(look.inkQuiet)
			TextField(text: $query, prompt: Text(.searchAsk).foregroundStyle(look.inkQuiet)) { Text(.searchAsk) }
				.writing(.row)
				.autocorrectionDisabled()
				.textInputAutocapitalization(.never)
				.submitLabel(.search)
				.focused($isFocused)
		}
		.padding(.horizontal, 12)
		.frame(minHeight: 44)
		.surface(.capsule, look.lift, look.shadowFloat)
		.contentShape(.capsule)
		.onTapGesture { isFocused = true }
	}
}
