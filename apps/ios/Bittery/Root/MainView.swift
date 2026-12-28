import SwiftUI

extension EnvironmentValues {
	@Entry var usesDesktopServer = false
}

/// Everything behind the gate: the place that is open, and the bar below it.
struct MainView: View {
	let core: any CoreClient
	let account: AccountStatus
	let root: RootModel
	@Bindable var places: Places
	let messages: Messages
	let opened: OpenedFiles
	@State private var items: ItemsModel
	/// What the search shows before somebody writes.
	@State private var lately: ItemsModel
	@State private var search: SearchModel
	@State private var copier: Copier
	@State private var pictures: Pictures
	@State private var unsaved: UnsavedModel
	@State private var isLeaving = false
	@State private var security: SecurityModel
	@State private var deeds: VaultDeeds
	@State private var team: TeamModel
	@State private var ofVault: OfVault?
	@State private var isWriting = false
	/// The form that a Lock has closed.
	@State private var reopened: Reopened?
	@State private var hasAskedForDraft = false
	/// Some Vaults stay at home, and nothing says which.
	@State private var isTravelling = false
	@State private var isSigningIn = false
	/// Somebody has answered whether iOS may show suggestions.
	@State private var suggestionsAsked = 0
	@Namespace private var rows
	@Environment(\.look) private var look
	@Environment(\.horizontalSizeClass) private var width

	init(
		core: any CoreClient, account: AccountStatus, root: RootModel, places: Places, messages: Messages, opened: OpenedFiles
	) {
		(self.core, self.account, self.root, self.places, self.messages, self.opened) = (core, account, root, places, messages, opened)
		let id = account.accountId
		_items = State(initialValue: ItemsModel(core: core, accountId: id, place: places.items))
		_lately = State(initialValue: ItemsModel(core: core, accountId: id, place: .everything, sorting: .byUse))
		_search = State(initialValue: SearchModel(core: core, accountId: id))
		_copier = State(initialValue: Copier(core: core, accountId: id, messages: messages))
		_security = State(initialValue: SecurityModel(core: core, accountId: id, messages: messages))
		let memory = VaultMemory(accountId: id)
		_deeds = State(initialValue: VaultDeeds(core: core, accountId: id, messages: messages, memory: memory))
		_team = State(initialValue: TeamModel(core: core, accountId: id, messages: messages, memory: memory))
		_unsaved = State(initialValue: UnsavedModel(core: core, accountId: id, messages: messages))
		_pictures = State(initialValue: Pictures(core: core, iconServer: account.iconServer))
	}

	var body: some View {
		TabView(selection: $places.main) {
			ForEach(MainPlace.allCases, id: \.self) { main in
				Tab(value: main, role: main == .search ? .search : nil) { place(main) } label: {
					Label { Text(main.label) } icon: { Image(main.sign) }
				}
				// On an iPad iOS paints it red, and a number is no alarm.
				.badge(main == .security && !isWide ? security.toDo : 0)
			}
		}
		.shrinkingTabBar()
		.searchOpensWriting()
		.sensoryFeedback(.selection, trigger: places.main)
		.onChange(of: places.main) { _, main in if main != .search { search.end() } }
		.question(isPresented: $isLeaving, from: "person", in: rows) { LogOutQuestion(core: core, account: account) }
		.question(isPresented: $isSigningIn) { SessionEndedQuestion(core: core, account: account, root: root) }
		.sheet(item: $ofVault, content: sheet)
		.question(isPresented: Binding { deeds.unreadable != nil } set: { if !$0 { deeds.unreadable = nil } }) {
			if let unreadable = deeds.unreadable { UnreadableQuestion(unreadable: unreadable, deeds: deeds) }
		}
		.sheet(isPresented: $isWriting) {
			if let newVaultId {
				EntryForm(
					model: EntryModel(
						core: core, accountId: account.accountId, messages: messages,
						draft: EntryDraft(category: .login, vaultId: newVaultId)),
					ways: items.places, person: account.displayIdentity?.name ?? "", onSaved: showNew
				)
				.growing(from: "new", in: rows)
			}
		}
		.sheet(item: $reopened) { form in
			EntryForm(model: form.model, ways: items.places, person: account.displayIdentity?.name ?? "", onSaved: form.model.isNew ? showNew : { _, _ in })
		}
		.onChange(of: places.items) { _, place in
			let before = items.places
			items = ItemsModel(core: core, accountId: account.accountId, place: place, places: before)
		}
		.showing(opened, messages)
		// Sheets need them, too.
		.environment(copier)
		.environment(\.pictures, pictures)
		.environment(\.usesDesktopServer, account.displayIdentity?.usesDesktopServer == true)
		.onChange(of: account.iconServer) { _, server in pictures = Pictures(core: core, iconServer: server) }
		.task(id: ObjectIdentifier(items)) { await items.watchPlaces() }
		.task { await security.watch() }
		// Somebody was writing when Bittery locked.
		.task(id: items.places == nil) {
			guard let places = items.places, !hasAskedForDraft else { return }
			hasAskedForDraft = true
			let writable = places.vaults.filter { $0.canWrite && $0.unconfirmedKeyId == nil }.map(\.vaultId)
			reopened = await EntryModel.reopened(core: core, accountId: account.accountId, messages: messages, writable: writable).map(Reopened.init)
		}
		.task(id: suggestionsAsked) { await suggest() }
		.task { await core.watch(.travelMode(accountId: account.accountId)) { if case .travelMode(let mode)? = $0 { isTravelling = mode.isOn } } }
		// Nothing tells this Device that somebody has joined or invited this person.
		.task(id: root.visits) { await team.read() }
		// Somebody has deleted it, or this person does not see it any more.
		.onChange(of: vault == nil) { _, isGone in if isGone, case .vault = items.place, items.places != nil { places.show(.everything) } }
		.task(id: ObjectIdentifier(items)) { await items.noteOpened() }
		.task(id: Order(model: ObjectIdentifier(items), sorting: items.sorting)) { await items.watchList() }
	}

	/// What iOS shows above the keyboard follows the Items for as long as the Account is open.
	private func suggest() async {
		guard Home.suggests == true else { return await Suggestions.shared.empty() }
		let everything = ObservationRequest.itemList(accountId: account.accountId, place: .everything, sorting: nil, utcOffsetMinutes: 0)
		do {
			for try await projection in core.observe(everything) {
				// A Lock leaves them, or they would be missing whenever somebody needs them.
				guard case .itemList? = projection else { continue }
				await Suggestions.shared.follow(account.accountId, core)
			}
		} catch {}
	}

	private struct Reopened: Identifiable {
		let model: EntryModel
		var id: ObjectIdentifier { ObjectIdentifier(model) }
	}

	private enum OfVault: Hashable, Identifiable {
		case new, edit(String), members(String)
		var id: Self { self }
	}

	@ViewBuilder private func sheet(_ ofVault: OfVault) -> some View {
		switch ofVault {
		case .new: form(nil)
		case .edit(let id): if let vault = items.vault(id) { form(vault) }
		case .members(let id): if let vault = items.vault(id) { MembersView(core: core, accountId: account.accountId, vault: vault, deeds: deeds) }
		}
	}

	private func form(_ vault: VaultProjection?) -> some View {
		VaultForm(
			model: VaultFormModel(
				core: core, accountId: account.accountId, deeds: deeds, vault: vault, nextColor: items.places?.nextVaultColor ?? .teal),
			vaults: { vaults }, onSaved: { if vault == nil { places.show(.vault(vaultId: $0)) } })
	}

	private func head(_ vault: VaultProjection) -> VaultHead {
		VaultHead(
			vault: vault, isClosed: items.count == 0 && (items.list?.unreadable ?? 0) > 0, me: account.displayName,
			deeds: deeds, onEdit: { ofVault = .edit(vault.vaultId) }, onMembers: { ofVault = .members(vault.vaultId) },
			onLeave: { places.show(.everything) })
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

	/// Nothing is sent before somebody has done this.
	private var waiting: WaitingNotice? {
		switch account.waitingReason {
		case .serverKeyMismatch:
			WaitingNotice(
				text: .errorServerKeyMismatch, action: .privateRoutes,
				onEnter: { places.open(.settings) }, onReplace: { root.enterAddress() }
			)
		case .serverClosed: WaitingNotice(text: .doorNewAddress, action: .doorNewAddressAction, onEnter: { root.enterAddress() })
		case .reauthenticationRequired: WaitingNotice(text: .sessionEndedNotice, action: .sessionEndedAction, onEnter: { isSigningIn = true })
		case .deviceSignedOut, .removedFromTeam, .accountDeleted, nil: nil
		}
	}

	private var vaults: [VaultProjection] { items.places?.vaults ?? [] }

	private var notice: UnsavedNotice? {
		guard let ways = items.places, !ways.unsaved.isEmpty else { return nil }
		return UnsavedNotice(changes: ways.unsaved, vaults: ways.vaults, model: unsaved, me: account.displayName, deeds: deeds) { places.open(.item($0)) }
	}

	/// The Vault that somebody looks at, or the first one that takes something new.
	private var newVaultId: String? {
		let writable = (vaults).filter(\.canWrite)
		return (writable.first { $0.vaultId == vault?.vaultId } ?? writable.first)?.vaultId
	}

	/// The new Item opens in its list. A list that does not have it makes room for the one of everything.
	private func showNew(_ itemId: String, in vaultId: String) {
		if vault?.vaultId != vaultId { places.show(.everything) } else { places.main = .items }
		places.open(.item(itemId))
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
		case .items: ItemsPage(model: items, places: places, rows: rows, offline: account.offline, unsaved: notice,
			waiting: waiting, team: TeamNotices(model: team, deeds: deeds, vaults: vaults) { places.main = .team }, head: head, onNewVault: { ofVault = .new })
		case .search: SearchPage(model: search, lately: lately, items: items, places: places, rows: rows)
		case .security: SecurityPage(model: security, vaults: vaults, onLostDevice: { places.open(.devices) }) { places.open(.newPassword($0)) }
		case .team:
			TeamPage(
				model: team, deeds: deeds, vaults: vaults, formerMembers: security.report?.formerMembers ?? [], onPerson: { places.open(.person($0)) },
				onFormer: { places.open(.former($0)) })
		}
	}

	@ToolbarContentBuilder private var tools: some ToolbarContent {
		ToolbarItem(placement: .topBarTrailing) {
			Button { isWriting = true } label: { Image(.lucidePlus) }.accessibilityLabel(Text(.itemNew)).disabled(newVaultId == nil)
		}
		.grows("new", in: rows)
		BarGap()
		ToolbarItem(placement: .topBarTrailing) {
			PersonMenu(
				account: account, model: root, onSettings: { places.open(.settings) }, onLinks: { places.open(.links) },
				onTrash: { places.open(.trash) },
				onLogOut: { isLeaving = true })
		}
		.grows("person", in: rows)
	}

	@ViewBuilder private func opened(_ place: Place, in main: MainPlace) -> some View {
		switch place {
		case .settings, .devices:
			SettingsView(
				core: core, account: account, messages: messages, vaults: vaults, team: team, isTravelling: isTravelling, showsDevices: place == .devices,
				onSuggestions: { suggestionsAsked += 1 }, onDeleted: root.noteDeleted, onLogOut: { isLeaving = true })
				.background { AppGround().ignoresSafeArea() }
		case .trash:
			TrashView(core: core, accountId: account.accountId, messages: messages, vaults: vaults)
				.background { AppGround().ignoresSafeArea() }
		case .links: OwnLinksView(core: core, accountId: account.accountId, messages: messages).background { AppGround().ignoresSafeArea() }
		case .person(let id):
			PersonPage(
				core: core, accountId: account.accountId, userId: id, model: team, deeds: deeds, vaults: vaults,
				onGone: { places[main].removeAll { $0 == place } })
				.background { AppGround().ignoresSafeArea() }
		case .former(let id):
			FormerPage(
				userId: id, security: security, model: team, vaults: vaults, onChange: { places.open(.newPassword($0)) }, onTeam: { places.main = .team })
				.background { AppGround().ignoresSafeArea() }
		case .newPassword(let id):
			ChangePasswordPage(
				core: core, accountId: account.accountId, itemId: id, security: security, vaults: vaults, messages: messages,
				onDone: { places[main].removeAll { $0 == place } })
		case .item(let id): item(id, in: main).navigationTransition(.zoom(sourceID: id, in: rows))
		}
	}

	private func item(_ itemId: String, in main: MainPlace) -> some View {
		OpenItemView(
			core: core, account: account, root: root, itemId: itemId, messages: messages, ways: items.places, security: security, isTravelling: isTravelling,
			onTag: { places.show(.tag(tag: $0)) }, onOpen: { places.open(.item($0)) },
			onNewPassword: { places.open(.newPassword(itemId)) }, onGone: { places[main].removeAll { $0 == .item(itemId) } })
	}
}
