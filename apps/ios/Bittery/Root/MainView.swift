import SwiftUI

/// Everything behind the gate: the place that is open, and the bar below it.
struct MainView: View {
	let core: any CoreClient
	let account: AccountStatus
	let root: RootModel
	@Bindable var places: Places
	let messages: Messages
	@State private var items: ItemsModel
	/// What the search shows before somebody writes.
	@State private var lately: ItemsModel
	@State private var search: SearchModel
	@State private var copier: Copier
	@State private var pictures: Pictures
	@State private var isLeaving = false
	@Namespace private var rows
	@Environment(\.look) private var look
	@Environment(\.horizontalSizeClass) private var width

	init(core: any CoreClient, account: AccountStatus, root: RootModel, places: Places, messages: Messages) {
		(self.core, self.account, self.root, self.places, self.messages) = (core, account, root, places, messages)
		let id = account.accountId
		_items = State(initialValue: ItemsModel(core: core, accountId: id, place: places.items))
		_lately = State(initialValue: ItemsModel(core: core, accountId: id, place: .everything, sorting: .byUse))
		_search = State(initialValue: SearchModel(core: core, accountId: id))
		_copier = State(initialValue: Copier(core: core, accountId: id, messages: messages))
		_pictures = State(initialValue: Pictures(core: core, serverUrl: account.displayIdentity?.serverUrl ?? ""))
	}

	var body: some View {
		TabView(selection: $places.main) {
			ForEach(MainPlace.allCases, id: \.self) { main in
				Tab(value: main, role: main == .search ? .search : nil) { place(main) } label: {
					Label { Text(main.label) } icon: { Image(main.sign) }
				}
			}
		}
		.shrinkingTabBar()
		.searchOpensWriting()
		.sensoryFeedback(.selection, trigger: places.main)
		.onChange(of: places.main) { _, main in if main != .search { search.end() } }
		.environment(copier)
		.environment(\.pictures, pictures)
		.question(isPresented: $isLeaving, from: "person", in: rows) { LogOutQuestion(core: core, accountId: account.accountId) }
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

	private func place(_ main: MainPlace) -> some View {
		HStack(spacing: 0) {
			NavigationStack(path: path(of: main)) {
				first(main)
					.background { AppGround().ignoresSafeArea() }
					.toolbar { tools }
					.navigationDestination(for: Place.self) { opened($0, in: main) }
			}
			.searching(main == .search ? search : nil, in: vault?.name)
			.frame(maxWidth: isWide && holdsItems(main) ? 420 : .infinity)
			if isWide, holdsItems(main) {
				look.line.frame(width: 1).ignoresSafeArea()
				NavigationStack {
					if let itemId = places.openItem(in: main) { item(itemId, in: main).id(itemId) }
					else { AppGround().ignoresSafeArea().overlay { Image(.logoSign).foregroundStyle(look.line).accessibilityHidden(true) } }
				}
			}
		}
	}

	private var vault: VaultProjection? { if case .vault(let id) = items.place { items.vault(id) } else { nil } }

	private func holdsItems(_ main: MainPlace) -> Bool { main == .items || main == .search }

	/// On an iPad the open Item stands beside its list and not on top of it.
	private func path(of main: MainPlace) -> Binding<[Place]> {
		guard isWide else { return $places[main] }
		return Binding {
			places[main].filter { if case .item = $0 { false } else { true } }
		} set: { path in
			places[main] = path + (places.openItem(in: main).map { [.item($0)] } ?? [])
		}
	}

	@ViewBuilder private func first(_ main: MainPlace) -> some View {
		switch main {
		case .items: ItemsPage(model: items, places: places, rows: rows)
		case .search: SearchPage(model: search, lately: lately, items: items, places: places, rows: rows)
		case .security, .team: Color.clear.navigationTitle(Text(main.label)).toolbarTitleDisplayMode(.inlineLarge)
		}
	}

	@ToolbarContentBuilder private var tools: some ToolbarContent {
		ToolbarItem(placement: .topBarTrailing) {
			Button {} label: { Image(.lucidePlus) }.accessibilityLabel(Text(.itemNew))
		}
		BarGap()
		ToolbarItem(placement: .topBarTrailing) {
			PersonMenu(
				account: account, model: root, onSettings: { places.open(.settings) }, onTrash: { places.open(.trash) },
				onLogOut: { isLeaving = true })
		}
		.grows("person", in: rows)
	}

	@ViewBuilder private func opened(_ place: Place, in main: MainPlace) -> some View {
		switch place {
		case .settings:
			SettingsView(core: core, account: account, messages: messages) { isLeaving = true }
				.background { AppGround().ignoresSafeArea() }
		case .trash:
			TrashView(core: core, accountId: account.accountId, messages: messages, vaults: items.places?.vaults ?? [])
				.background { AppGround().ignoresSafeArea() }
		case .item(let id): item(id, in: main).navigationTransition(.zoom(sourceID: id, in: rows))
		}
	}

	private func item(_ itemId: String, in main: MainPlace) -> some View {
		OpenItemView(
			core: core, accountId: account.accountId, itemId: itemId, messages: messages, vaults: items.places?.vaults ?? [],
			tags: items.places?.tags ?? [], onTag: { places.show(.tag(tag: $0)) },
			onGone: { places[main].removeAll { $0 == .item(itemId) } })
	}
}
