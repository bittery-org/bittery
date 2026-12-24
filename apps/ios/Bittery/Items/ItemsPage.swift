import SwiftUI

/// The first page: the ways in, and what is there.
struct ItemsPage: View {
	let model: ItemsModel
	let places: Places
	let rows: Namespace.ID
	let offline: OfflineStatus?
	let unsaved: UnsavedNotice?
	let newAddress: NewAddressNotice?

	var body: some View {
		Group {
			if model.list != nil, model.count == 0, model.list?.unreadable == 0 {
				ScrollView {
					head
					nothing
				}
			} else {
				ItemsView(
					model: model, onOpen: { places.open(.item($0)) }, onOpenVault: { places.show(.vault(vaultId: $0)) }, rows: rows
				) { head }
			}
		}
		.navigationTitle(Text(verbatim: title))
		.toolbarTitleDisplayMode(.inlineLarge)
	}

	@ViewBuilder private var head: some View {
		if let newAddress { newAddress.padding(.bottom, 4) }
		if let unsaved { unsaved.padding(.bottom, 4) }
		if let offline { OfflineLine(offline: offline).padding(.bottom, 4) }
		Filters(place: model.place, ways: model.places) { places.show($0) }
		if let vault { SeenBy(vault: vault) }
	}

	private var title: String {
		switch model.place {
		case .everything, .trash: String(localized: .items)
		case .favorites: String(localized: .favorites)
		case .vault: vault?.name ?? ""
		case .tag(let tag): tag
		}
	}

	private var vault: VaultProjection? { if case .vault(let id) = model.place { model.vault(id) } else { nil } }

	@ViewBuilder private var nothing: some View {
		switch model.place {
		// This Device never had anything. That must not look like an Account without Items.
		case .everything where offline != nil && offline?.completeAt == nil:
			EmptyPlace(sign: .lucideWifiOff, title: .offlineNothingTitle, text: .offlineNothingText)
		case .favorites:
			EmptyPlace(sign: .lucideStar, title: .favoritesNone, text: .favoritesNoneText) { toAll }
		case .tag(let tag): EmptyPlace(sign: .lucideTag, title: .tagNone(tag: tag), text: .tagNoneText) { toAll }
		case .everything, .vault, .trash: EmptyPlace(sign: .lucideKeyRound, title: .vaultEmpty)
		}
	}

	private var toAll: some View { Button { places.show(.everything) } label: { Text(.allItems) }.bitteryButton(.normal, .big) }
}

/// Who sees this Vault.
private struct SeenBy: View {
	let vault: VaultProjection
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 8) {
			VaultSign(vault: vault, size: 16)
			Text(seenBy).writing(.small).foregroundStyle(look.inkQuiet).lineLimit(1)
			Spacer(minLength: 0)
		}
		.padding(.horizontal, 28)
		.padding(.top, 8)
	}

	private var seenBy: LocalizedStringResource {
		let others = vault.members.filter { !$0.isYou }.map { $0.name.split(separator: " ").first.map(String.init) ?? $0.email }
		return others.isEmpty ? .vaultSeenByYou : .vaultSeenBy(people: others.formatted(.list(type: .and)))
	}
}
