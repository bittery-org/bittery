import SwiftUI

struct Choice: Identifiable {
	let id: String
	let label: String
	/// Another word that finds it, like the short form of a Vault.
	var alias: String?
	/// Two people can have the same name.
	var detail: String?
}

struct ChoiceWords: View {
	let choice: Choice
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(verbatim: choice.label).writing(.row.quiet)
			if let detail = choice.detail { Text(verbatim: detail).writing(.small).foregroundStyle(look.inkSoft) }
		}
		.padding(.vertical, 4)
	}
}

/// A place to choose that also works with 60 Vaults. Up to eight choices it shows no search field.
struct Chooser<ChoiceSign: View>: View {
	private static var few: Int { 8 }
	let title: LocalizedStringResource
	let ask: LocalizedStringResource
	let choices: [Choice]
	/// These stand on top, under a word of their own.
	var first: [String] = []
	var firstLabel: LocalizedStringResource = .usedLast
	let chosen: String?
	let onChoose: (String) -> Void
	/// The way to one that is not there yet.
	var new: (label: LocalizedStringResource, action: () -> Void)?
	@ViewBuilder let sign: (String) -> ChoiceSign
	@State private var query = ""
	@Environment(\.dismiss) private var dismiss

	var body: some View {
		NavigationStack {
			List {
				if choices.count > Self.few, query.isEmpty, !first.isEmpty {
					Section { rows(first.compactMap { id in choices.first { $0.id == id } }) } header: { Text(firstLabel) }
				}
				Section { rows(found) }
				if let new {
					Button {
						dismiss()
						new.action()
					} label: {
						HStack(spacing: 10) {
							Sign(.lucidePlus)
							Text(new.label).writing(.row.quiet)
							Spacer()
						}
						.frame(minHeight: 48)
						.contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
					.listRowBackground(Color.clear)
					.listRowSeparator(.hidden)
					.listRowInsets(.init(top: 0, leading: 20, bottom: 0, trailing: 20))
				}
			}
			.listStyle(.plain)
			.scrollContentBackground(.hidden)
			.navigationTitle(Text(title))
			.navigationBarTitleDisplayMode(.inline)
			.searchable(ifMany: choices.count > Self.few, text: $query, prompt: Text(ask))
		}
		.presentationDetents(choices.count > Self.few ? [.medium, .large] : [.height(CGFloat(choices.count + (new == nil ? 0 : 1)) * 52 + 76), .large])
		.sheetGround()
		.bitteryLook()
	}

	private var found: [Choice] {
		guard !query.isEmpty else { return choices }
		return choices.filter {
			$0.label.localizedStandardContains(query) || $0.alias?.localizedStandardContains(query) == true
		}
	}

	private func rows(_ choices: [Choice]) -> some View {
		ForEach(choices) { choice in
			Button {
				onChoose(choice.id)
				dismiss()
			} label: {
				HStack(spacing: 10) {
					sign(choice.id)
					ChoiceWords(choice: choice)
					Spacer()
					if choice.id == chosen { Sign(.lucideCheck, size: 16) }
				}
				.frame(minHeight: 48)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityAddTraits(choice.id == chosen ? .isSelected : [])
			.listRowBackground(Color.clear)
			.listRowSeparator(.hidden)
			.listRowInsets(.init(top: 0, leading: 20, bottom: 0, trailing: 20))
		}
	}
}

extension View {
	@ViewBuilder fileprivate func searchable(ifMany isMany: Bool, text: Binding<String>, prompt: Text) -> some View {
		if isMany { searchable(text: text, placement: .navigationBarDrawer(displayMode: .always), prompt: prompt) } else { self }
	}
}
