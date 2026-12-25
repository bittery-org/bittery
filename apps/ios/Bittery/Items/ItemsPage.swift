import SwiftUI

/// The first page: the ways in, and what is there.
struct ItemsPage: View {
	let model: ItemsModel
	let places: Places
	let rows: Namespace.ID
	let offline: OfflineStatus?
	let unsaved: UnsavedNotice?
	let waiting: WaitingNotice?
	let team: TeamNotices
	let head: (VaultProjection) -> VaultHead
	let onNewVault: () -> Void

	var body: some View {
		Group {
			if model.list != nil, model.count == 0, model.list?.unreadable == 0 {
				ScrollView {
					above
					nothing
				}
			} else {
				ItemsView(
					model: model, onOpen: { places.open(.item($0)) }, onOpenVault: { places.show(.vault(vaultId: $0)) }, rows: rows
				) { above }
			}
		}
		.navigationTitle(Text(verbatim: title))
		.toolbarTitleDisplayMode(.inlineLarge)
	}

	@ViewBuilder private var above: some View {
		if let waiting { waiting.padding(.bottom, 4) }
		if let unsaved { unsaved.padding(.bottom, 4) }
		if case .everything = model.place { team.padding(.bottom, 4) }
		if let offline { OfflineLine(offline: offline).padding(.bottom, 4) }
		Filters(place: model.place, ways: model.places, onChoose: { places.show($0) }, onNewVault: onNewVault)
		if let vault { head(vault) }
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
		case .vault where vault == nil:
			EmptyPlace(sign: .lucideFolder, title: .vaultMissing, text: .vaultMissingText) { toAll }
		case .vault:
			let others = (vault?.members ?? []).filter { !$0.isYou }.map { firstName($0.name) }
			EmptyPlace(
				sign: .lucideKeyRound, title: .vaultEmpty,
				text: others.isEmpty ? .vaultEmptyOnlyYou : others.count == 1 ? .vaultEmptyOneOther(people: others[0]) : .vaultEmptyOthers(people: peopleWord(others)))
		case .everything, .trash: EmptyPlace(sign: .lucideKeyRound, title: .vaultEmpty)
		}
	}

	private var toAll: some View { Button { places.show(.everything) } label: { Text(.allItems) }.bitteryButton(.normal, .big) }
}
