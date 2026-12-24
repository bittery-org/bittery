import SwiftUI

/// Everything behind the gate: the place that is open, and the bar below it.
struct MainView: View {
	let core: any CoreClient
	let account: AccountStatus
	let root: RootModel
	@Bindable var places: Places
	let messages: Messages
	@State private var items: ItemsModel
	@State private var search: SearchModel
	@State private var copier: Copier
	@State private var pictures: Pictures
	@State private var isLeaving = false
	@State private var hasKeyboard = false
	@Namespace private var rows
	@Environment(\.look) private var look
	@Environment(\.horizontalSizeClass) private var width

	init(core: any CoreClient, account: AccountStatus, root: RootModel, places: Places, messages: Messages) {
		(self.core, self.account, self.root, self.places, self.messages) = (core, account, root, places, messages)
		let id = account.accountId
		_items = State(initialValue: ItemsModel(core: core, accountId: id, place: places.items))
		_search = State(initialValue: SearchModel(core: core, accountId: id))
		_copier = State(initialValue: Copier(core: core, accountId: id, messages: messages))
		_pictures = State(initialValue: Pictures(core: core, serverUrl: account.displayIdentity?.serverUrl ?? ""))
	}

	var body: some View {
		HStack(spacing: 0) {
			NavigationStack(path: isWide ? pathWithoutItem : $places.path) {
				page { first }
					.navigationDestination(for: Place.self) { opened($0).hiddenBar(canGoBack: true) }
			}
			.frame(maxWidth: isWide ? 420 : .infinity)
			if isWide {
				look.line.frame(width: 1).ignoresSafeArea()
				Group {
					if let itemId = places.openItem { item(itemId, onBack: nil).id(itemId) }
					else { AppGround().ignoresSafeArea().overlay { Image(.logoSign).foregroundStyle(look.line).accessibilityHidden(true) } }
				}
				.frame(maxWidth: .infinity)
			}
		}
		.onKeyboard { hasKeyboard = $0 }
		.environment(copier)
		.environment(\.pictures, pictures)
		.question(isPresented: $isLeaving) { LogOutQuestion(core: core, accountId: account.accountId) }
		.onChange(of: places.items) { _, place in
			let before = items.places
			items = ItemsModel(core: core, accountId: account.accountId, place: place, places: before)
		}
		.task(id: ObjectIdentifier(items)) { await items.watchPlaces() }
		.task(id: ObjectIdentifier(items)) { await items.noteOpened() }
		.task(id: Order(model: ObjectIdentifier(items), sorting: items.sorting)) { await items.watchList() }
	}

	private struct Order: Hashable {
		let model: ObjectIdentifier
		let sorting: ItemSorting?
	}

	/// An iPad has room for the list and the open Item beside each other.
	private var isWide: Bool { width == .regular }

	private var pathWithoutItem: Binding<[Place]> {
		Binding {
			places.path.filter { if case .item = $0 { false } else { true } }
		} set: { places.path = $0 + (places.openItem.map { [.item($0)] } ?? []) }
	}

	@ViewBuilder private var first: some View {
		switch places.main {
		case .items: ItemsPage(model: items, search: search, places: places, rows: rows)
		case .security, .team: Color.clear
		}
	}

	@ViewBuilder private func opened(_ place: Place) -> some View {
		switch place {
		case .settings: page { SettingsView(core: core, account: account, messages: messages) { isLeaving = true } }
		case .trash:
			page { TrashView(core: core, accountId: account.accountId, messages: messages, vaults: items.places?.vaults ?? []) }
		case .item(let id): item(id) { places.path.removeAll { $0 == .item(id) } }.navigationTransition(.zoom(sourceID: id, in: rows))
		}
	}

	private func item(_ itemId: String, onBack: (() -> Void)?) -> some View {
		OpenItemView(
			core: core, accountId: account.accountId, itemId: itemId, messages: messages, vaults: items.places?.vaults ?? [],
			tags: items.places?.tags ?? [], onTag: { places.items = .tag(tag: $0) }, onBack: onBack)
	}

	private func page(@ViewBuilder content: @escaping () -> some View) -> some View {
		PlaceFrame(query: $search.query, vault: vault?.name) {
			PersonMenu(
				account: account, model: root, onSettings: { go(to: .settings) }, onTrash: { go(to: .trash) },
				onLogOut: { isLeaving = true })
		} content: {
			content()
		}
		.background { AppGround().ignoresSafeArea() }
		.safeAreaInset(edge: .bottom, spacing: 0) {
			// Whoever writes needs the room.
			if !hasKeyboard { Dock(places: places) }
		}
		.hiddenBar(canGoBack: true)
		.onChange(of: search.query) { _, query in if !query.isEmpty { (places.main, places.path) = (.items, []) } }
	}

	private var vault: VaultProjection? { if case .vault(let id) = items.place { items.vault(id) } else { nil } }

	private func go(to place: Place) {
		search.query = ""
		if places.path != [place] { places.path = [place] }
	}
}

private struct Dock: View {
	let places: Places
	@Environment(\.look) private var look

	var body: some View {
		HStack(spacing: 10) {
			HStack(spacing: 0) {
				ForEach(MainPlace.allCases, id: \.self) { one in
					Button { places.main = one } label: { word(one) }
						.buttonStyle(PressedStyle())
						.accessibilityAddTraits(one == here ? .isSelected : [])
				}
			}
			.padding(4)
			.frame(minHeight: 60)
			.surface(.capsule, look.lift, look.shadowFloat)
			.accessibilityElement(children: .contain)
			.accessibilityLabel(Text(.navPlaces))
			Button {} label: {
				Sign(.lucidePlus, size: 24).frame(width: 60, height: 60).surface(.circle, look.lift, look.shadowFloat)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.itemNew))
		}
		.padding(.init(top: 36, leading: 16, bottom: 12, trailing: 16))
		.background {
			// The list runs out into the ground.
			LinearGradient(
				stops: [.init(color: look.page.opacity(0), location: 0), .init(color: look.page, location: 0.35)],
				startPoint: .top, endPoint: .bottom
			)
			.ignoresSafeArea(edges: .bottom)
			.allowsHitTesting(false)
		}
		.sensoryFeedback(.selection, trigger: places.main)
	}

	/// None of the three while another page is open. An open Item belongs to its list.
	private var here: MainPlace? {
		places.path.allSatisfy { if case .item = $0 { true } else { false } } ? places.main : nil
	}

	private func word(_ one: MainPlace) -> some View {
		VStack(spacing: 4) {
			Sign(one.sign, size: 24)
			// Three words share one line on every phone, so they grow only as far as they fit.
			Text(one.label).writing(.tiny.medium.with { $0.lineHeight = 1.2 }, upTo: .xLarge).lineLimit(1)
		}
		.foregroundStyle(one == here ? look.ink : look.inkQuiet)
		.frame(maxWidth: .infinity, minHeight: 52)
		.background(one == here ? look.quiet : .clear, in: .capsule)
		.contentShape(.capsule)
	}
}
