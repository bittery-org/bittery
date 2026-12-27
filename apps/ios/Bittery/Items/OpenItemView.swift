import SwiftUI

/// An open Item. It fills the screen, and the finger brings it back into its row.
struct OpenItemView: View {
	let vaults: [VaultProjection]
	let tags: [TagLook]
	let onTag: (String) -> Void
	let onGone: () -> Void
	/// The other places of this Account, for the form.
	let ways: ItemPlacesProjection?
	let onOpen: (String) -> Void
	let account: AccountStatus
	let root: RootModel
	let security: SecurityModel
	let isTravelling: Bool
	let onNewPassword: () -> Void
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages
	/// What lies above the page. It keeps the Item as it was, whatever another Device does with it meanwhile.
	@State private var above: Above?
	@State private var isMoving = false
	/// The Vaults of every open Account that take an Item.
	@State private var writable: [WritableVaultProjection] = []
	/// iOS shows no sheet while another one goes.
	@State private var wantsToMove = false
	@Namespace private var sheets
	@State private var model: OpenItemModel
	@State private var unsaved: UnsavedModel
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	init(
		core: any CoreClient, account: AccountStatus, root: RootModel, itemId: String, messages: Messages, ways: ItemPlacesProjection?,
		security: SecurityModel, isTravelling: Bool,
		onTag: @escaping (String) -> Void, onOpen: @escaping (String) -> Void, onNewPassword: @escaping () -> Void, onGone: @escaping () -> Void
	) {
		(vaults, tags, self.ways) = (ways?.vaults ?? [], ways?.tags ?? [], ways)
		(self.onTag, self.onOpen, self.onGone, self.core, self.messages) = (onTag, onOpen, onGone, core, messages)
		let accountId = account.accountId
		(self.account, self.root, self.accountId, self.security, self.onNewPassword) = (account, root, accountId, security, onNewPassword)
		self.isTravelling = isTravelling
		_unsaved = State(initialValue: UnsavedModel(core: core, accountId: accountId, messages: messages))
		_model = State(initialValue: OpenItemModel(core: core, accountId: accountId, itemId: itemId, messages: messages))
	}

	var body: some View {
		ScrollView {
			if let item = model.item {
				VStack(alignment: .leading, spacing: 0) {
					ItemHead(item: item.listed, page: item.page, vault: vaults.first { $0.vaultId == item.listed.vaultId })
					if let mark = item.content.unsaved { UnsavedNote(mark: mark, vaults: vaults, model: unsaved).padding(.top, 16) }
					if item.content.ownVersion != nil { VersionQuestion(item: item, model: model, isShown: shown.contains(VersionQuestion.secrets)).padding(.top, 16) }
					SignInSteps(item: item, model: model, shown: shown).padding(.top, 20)
					if item.content.unsaved == nil, item.content.ownVersion == nil {
						PasswordHint(security: security, itemId: item.listed.itemId, onChange: onNewPassword)
					}
					ItemValues(item: item, model: model, shown: shown, messages: messages).padding(.top, 12)
					foot(item.content)
				}
				.padding(.horizontal, 20)
				.padding(.top, 12)
				.padding(.bottom, 24)
			}
		}
		.scrollBounceBehavior(.basedOnSize)
		// A password that somebody has scrolled away must not shine through.
		.solidEdges()
		.toolbarBackground(look.lift.top, for: .navigationBar)
		.toolbarBackgroundVisibility(.visible, for: .navigationBar)
		.safeAreaInset(edge: .bottom, spacing: 0) {
			Color.clear.frame(height: 0).background(look.lift.bottom, ignoresSafeAreaEdges: .bottom)
		}
		.toolbar { tools }
		.background { LinearGradient(colors: [look.lift.top, look.lift.bottom], startPoint: .top, endPoint: .bottom).ignoresSafeArea() }
		.sheet(item: $above, onDismiss: { afterwards() }) { above in
			switch above {
			case .form(let item):
				EntryForm(
					model: EntryModel(core: core, accountId: accountId, messages: messages, editing: item), ways: ways, person: "",
					onSaved: { _, _ in })
			case .link(let item):
				ShareView(
					core: core, item: item, account: account, messages: messages, onTeam: teamWay(item),
					onAllLinks: { self.above = .links(item) })
			case .links(let item): ItemLinksView(core: core, item: item, messages: messages) { self.above = .link(item) }
			}
		}
		.sheet(isPresented: $isMoving) {
			if let item = model.item?.content {
				MoveChooser(
					item: item, here: targets(item), elsewhere: elsewhere(item), recent: ways?.recentVaultIds ?? [], root: root,
					onMove: { target in Task { await model.move(to: target) } })
			}
		}
		.task { await model.watch() }
		.task { await core.watch(.writableVaultCatalog) { if case .writableVaultCatalog(let catalog)? = $0 { writable = catalog.vaults } else { writable = [] } } }
		.onChange(of: model.isGone) { leaveIfGone() }
		.onChange(of: isTravelling) { leaveIfGone() }
	}

	private enum Above: Identifiable {
		case form(ItemProjection), link(ItemProjection), links(ItemProjection)

		var item: ItemProjection { switch self { case .form(let item), .link(let item), .links(let item): item } }

		var id: Int {
			switch self {
			case .form: 0
			case .link: 1
			case .links: 2
			}
		}
	}

	private func afterwards() {
		if wantsToMove { isMoving = true }
		wantsToMove = false
		leaveIfGone()
	}

	/// What somebody writes, and a link that stands here only once, stay until they are done with it.
	/// Only a journey takes them away, together with the Vault that stays at home.
	private func leaveIfGone() {
		if !model.isGone { return }
		if above == nil { onGone() } else if isTravelling, !vaults.contains(where: { $0.vaultId == above?.item.vaultId }) { above = nil }
	}

	/// Whoever has Bittery gets the Item in a Vault, and sees every change.
	private func teamWay(_ item: ItemProjection) -> (() -> Void)? {
		guard canWrite(item), targets(item).contains(where: { $0.vaultType == .team }) else { return nil }
		return {
			wantsToMove = true
			above = nil
		}
	}

	/// While somebody records the screen or shows it elsewhere, secrets stay hidden.
	private var shown: Set<String> { isCaptured ? [] : model.shown }

	@ToolbarContentBuilder private var tools: some ToolbarContent {
		ToolbarItemGroup(placement: .topBarTrailing) {
			// What was not saved has only its question.
			if let item = model.item, item.content.unsaved == nil {
				let isFavorite = item.content.favorite
				Button { Task { await model.toggleFavorite() } } label: {
					if isFavorite { Image(systemName: "star.fill").font(.system(size: 17)) } else { Image(.lucideStar) }
				}
				.accessibilityLabel(Text(isFavorite ? .itemFavoriteRemove : .itemFavoriteAdd))
				.sensoryFeedback(.selection, trigger: isFavorite)
				if canWrite(item.content) {
					Button { above = .form(item.content) } label: { Image(.lucidePencil) }.accessibilityLabel(Text(.itemEdit))
				}
				Menu {
					if account.displayIdentity?.usesDesktopServer != true {
						Button { above = .link(item.content) } label: { Label { Text(.itemShareWithLink) } icon: { Image(.lucideShare) } }
					}
					Button { above = .links(item.content) } label: { Label { Text(.itemShareHistory) } icon: { Image(.lucideLink) } }
					if canWrite(item.content) {
						Divider()
						Button { Task { if let copy = await model.duplicate() { onOpen(copy) } } } label: {
							Label { Text(.itemDuplicate) } icon: { Image(.lucideCopy) }
						}
						if !targets(item.content).isEmpty || !elsewhere(item.content).isEmpty {
							Button { isMoving = true } label: { Label { Text(.itemMove) } icon: { Image(.lucideFolderInput) } }
						}
						Button(role: .destructive) { Task { await model.trash() } } label: {
							Label { Text(.unsavedKindTrash) } icon: { Image(.lucideTrash2) }
						}
					}
				} label: { Image(.lucideEllipsis) }
				.tint(look.ink)
				.accessibilityLabel(Text(.itemMore))
			}
		}
	}

	private func canWrite(_ item: ItemProjection) -> Bool {
		item.editGuard != nil && vaults.contains { $0.vaultId == item.vaultId && $0.canWrite }
	}

	private func targets(_ item: ItemProjection) -> [VaultProjection] { vaults.filter { $0.canWrite && $0.vaultId != item.vaultId } }

	private func elsewhere(_ item: ItemProjection) -> [WritableVaultProjection] { Bittery.elsewhere(item, here: targets(item), writable) }

	private func foot(_ item: ItemProjection) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			look.line.frame(height: 1).padding(.top, 12)
			ViewThatFits(in: .horizontal) {
				HStack(spacing: 14) { footParts(item) }.lineLimit(1)
				VStack(alignment: .leading, spacing: 10) { footParts(item) }
			}
			.padding(.leading, 16)
			.padding(.top, 14)
		}
	}

	@ViewBuilder private func footParts(_ item: ItemProjection) -> some View {
		ForEach(item.data.tags, id: \.self) { tag in
			Button { onTag(tag) } label: {
				HStack(spacing: 8) {
					TagDot(color: tags.first { $0.name == tag }?.color ?? 0)
					Text(verbatim: tag).writing(.small.quiet)
				}
				.foregroundStyle(look.inkSoft)
				.padding(.horizontal, 12)
				.frame(minHeight: 32)
				.background(look.quiet, in: .capsule)
				.frame(minHeight: 44)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityLabel(Text(.tagNamed(tag: tag)))
		}
		Text(.itemChangedOn(date: longDate(item.updatedAt))).writing(.tiny).foregroundStyle(look.inkQuiet)
	}
}

private struct ItemHead: View {
	let item: ListedItem
	let page: URL?
	let vault: VaultProjection?
	@Environment(\.look) private var look
	@Environment(\.openURL) private var openURL
	@Environment(\.dynamicTypeSize) private var typeSize

	var body: some View {
		HStack(spacing: 14) {
			ItemTile(item: item, size: 48)
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: item.title).writing(.title).accessibilityAddTraits(.isHeader)
				let lines = typeSize >= .xxLarge ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2)) : AnyLayout(HStackLayout(spacing: 14))
				lines {
					// Only what a browser opens. The address of a server has no link.
					if let website = item.website, !item.steps.contains(.address), let page {
						Button { openURL(page) } label: {
							HStack(spacing: 4) {
								Text(verbatim: website).writing(.small.quiet).lineLimit(1)
								Sign(.lucideArrowUpRight, size: 14).foregroundStyle(look.inkQuiet)
							}
							.foregroundStyle(look.inkSoft)
							.contentShape(.rect.inset(by: -10))
						}
						.buttonStyle(PressedStyle())
						.accessibilityLabel(Text(.itemOpenWebsite(website: website)))
					} else {
						Text(item.category.label).writing(.small).foregroundStyle(look.inkQuiet)
					}
					if let vault {
						HStack(spacing: 6) {
							VaultSign(vault: vault, size: 14)
							Text(verbatim: vault.name).writing(.small).lineLimit(typeSize >= .xxLarge ? 3 : 1).truncationMode(.middle).foregroundStyle(look.inkQuiet)
						}
						.layoutPriority(1)
					}
				}
			}
			Spacer(minLength: 0)
		}
	}
}

extension ItemCategory {
	var sign: ImageResource {
		switch self {
		case .login: .lucideGlobe
		case .secureNote: .lucideFileText
		case .creditCard: .lucideCreditCard
		case .identity: .lucideIdCard
		case .authenticator: .lucideSmartphone
		}
	}

	var label: LocalizedStringResource {
		switch self {
		case .login: .itemKindLogin
		case .secureNote: .itemKindNote
		case .creditCard: .itemKindCard
		case .identity: .itemKindIdentity
		case .authenticator: .itemKindAuthenticator
		}
	}
}
