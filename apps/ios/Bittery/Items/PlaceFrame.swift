import SwiftUI

/// The search and the person stand above every place.
struct PlaceFrame<Person: View, Content: View>: View {
	@Binding var query: String
	/// The Vault that the search begins in.
	let vault: String?
	@ViewBuilder let person: () -> Person
	@ViewBuilder let content: () -> Content
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 0) {
			HStack(spacing: 12) {
				SearchField(query: $query, ask: vault.map { .searchInVault(vault: $0) } ?? .searchAsk)
				person()
			}
			.padding(.horizontal, 16)
			.frame(minHeight: 60)
			content()
		}
		.frame(maxHeight: .infinity, alignment: .top)
	}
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
	let ask: LocalizedStringResource
	@FocusState private var isFocused: Bool
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 10) {
			Sign(.lucideSearch).foregroundStyle(look.inkQuiet)
			TextField(text: $query, prompt: Text(ask).foregroundStyle(look.inkQuiet)) { Text(ask) }
				.writing(.row)
				.autocorrectionDisabled()
				.textInputAutocapitalization(.never)
				.submitLabel(.search)
				.focused($isFocused)
			if !query.isEmpty {
				Button {
					query = ""
					isFocused = false
				} label: { Sign(.lucideX).foregroundStyle(look.inkQuiet).frame(width: 36, height: 44).contentShape(.rect) }
				.buttonStyle(PressedStyle())
				.accessibilityLabel(Text(.uiClose))
				.padding(.trailing, -6)
			}
		}
		.padding(.horizontal, 12)
		.frame(minHeight: 44)
		.surface(.capsule, look.lift, isFocused ? look.shadowRing + look.shadowFloat : look.shadowFloat)
		.contentShape(.capsule)
		.onTapGesture { isFocused = true }
	}
}
