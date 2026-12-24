import SwiftUI

/// The first page: the ways in, and what is there. What somebody types into the search takes its place.
struct ItemsPage: View {
	let model: ItemsModel
	let search: SearchModel
	let places: Places
	let rows: Namespace.ID
	@Environment(\.look) private var look

	var body: some View {
		if !search.written.isEmpty {
			SearchView(
				model: search, ways: model.places, vaultId: vault?.vaultId, onOpen: open,
				onPlace: { place in
					search.query = ""
					places.items = place
				},
				onTrash: {
					search.query = ""
					places.path = [.trash]
				}, rows: rows)
		} else {
			Filters(place: model.place, ways: model.places) { places.items = $0 }
			if let vault { VaultHead(vault: vault) }
			if model.list != nil, model.count == 0, model.list?.unreadable == 0 {
				ScrollView { nothing }
			} else {
				ItemsView(model: model, onOpen: open, onOpenVault: { places.items = .vault(vaultId: $0) }, rows: rows)
			}
		}
	}

	private var vault: VaultProjection? { if case .vault(let id) = model.place { model.vault(id) } else { nil } }

	private func open(_ itemId: String) { places.path.append(.item(itemId)) }

	@ViewBuilder private var nothing: some View {
		switch model.place {
		case .favorites:
			EmptyPlace(sign: .lucideStar, title: .favoritesNone, text: .favoritesNoneText) { toAll }
		case .tag(let tag): EmptyPlace(sign: .lucideTag, title: .tagNone(tag: tag), text: .tagNoneText) { toAll }
		case .everything, .vault, .trash: EmptyPlace(sign: .lucideKeyRound, title: .vaultEmpty)
		}
	}

	private var toAll: some View { Button { places.items = .everything } label: { Text(.allItems) }.bitteryButton(.normal, .big) }
}

/// Which Vault this is, and who sees it.
private struct VaultHead: View {
	let vault: VaultProjection
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 12) {
			VaultSign(vault: vault, size: 40, isTile: true)
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: vault.name).writing(.title).lineLimit(1).accessibilityAddTraits(.isHeader)
				Text(seenBy).writing(.small).foregroundStyle(look.inkQuiet).lineLimit(1)
			}
			Spacer(minLength: 0)
		}
		.padding(.horizontal, 28)
		.padding(.top, 12)
	}

	private var seenBy: LocalizedStringResource {
		let others = vault.members.filter { !$0.isYou }.map { $0.name.split(separator: " ").first.map(String.init) ?? $0.email }
		return others.isEmpty ? .vaultSeenByYou : .vaultSeenBy(people: others.formatted(.list(type: .and)))
	}
}
