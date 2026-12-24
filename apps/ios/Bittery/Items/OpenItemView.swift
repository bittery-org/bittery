import SwiftUI

/// An open Item. It fills the screen, and the finger brings it back into its row.
struct OpenItemView: View {
	let vaults: [VaultProjection]
	let tags: [TagLook]
	let onTag: (String) -> Void
	/// Missing in the right column of an iPad, where there is nowhere to go back to.
	let onBack: (() -> Void)?
	@State private var model: OpenItemModel
	@Environment(\.look) private var look
	@Environment(\.isSceneCaptured) private var isCaptured

	init(
		core: any CoreClient, accountId: String, itemId: String, messages: Messages, vaults: [VaultProjection], tags: [TagLook],
		onTag: @escaping (String) -> Void, onBack: (() -> Void)?
	) {
		(self.vaults, self.tags, self.onTag, self.onBack) = (vaults, tags, onTag, onBack)
		_model = State(initialValue: OpenItemModel(core: core, accountId: accountId, itemId: itemId, messages: messages))
	}

	var body: some View {
		VStack(spacing: 0) {
			tools
			ScrollView {
				if let item = model.item {
					VStack(alignment: .leading, spacing: 0) {
						ItemHead(item: item.listed, vault: vaults.first { $0.vaultId == item.listed.vaultId })
						SignInSteps(item: item, model: model, isShown: isShown).padding(.top, 20)
						ItemValues(item: item, model: model, isShown: isShown).padding(.top, 12)
						foot(item.content)
					}
					.padding(.horizontal, 20)
					.padding(.top, 12)
					.padding(.bottom, 24)
				}
			}
			.scrollBounceBehavior(.basedOnSize)
		}
		.background { LinearGradient(colors: [look.lift.top, look.lift.bottom], startPoint: .top, endPoint: .bottom).ignoresSafeArea() }
		.task { await model.watch() }
		.onChange(of: model.isGone) { _, isGone in if isGone { onBack?() } }
	}

	/// While somebody records the screen or shows it elsewhere, secrets stay hidden.
	private var isShown: Bool { model.isShown && !isCaptured }

	private var tools: some View {
		HStack(spacing: 0) {
			if let onBack {
				Button(action: onBack) {
					HStack(spacing: 8) {
						Sign(.lucideChevronLeft)
						Text(.uiBack).writing(.row)
					}
					.foregroundStyle(look.inkSoft)
					.frame(minHeight: 44)
					.contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
			}
			Spacer()
			if let item = model.item {
				let isFavorite = item.content.favorite
				Button { Task { await model.toggleFavorite() } } label: {
					Image(.lucideStar).resizable().frame(width: 20, height: 20)
						.overlay { if isFavorite { Image(systemName: "star.fill").resizable().frame(width: 19, height: 18) } }
						.foregroundStyle(isFavorite ? look.ink : look.inkSoft)
						.frame(width: 44, height: 44)
						.contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
				.accessibilityLabel(Text(isFavorite ? .itemFavoriteRemove : .itemFavoriteAdd))
				.sensoryFeedback(.selection, trigger: isFavorite)
			}
		}
		.padding(.horizontal, 16)
		.frame(minHeight: 56)
	}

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
	let vault: VaultProjection?
	@Environment(\.look) private var look
	@Environment(\.openURL) private var openURL

	var body: some View {
		HStack(spacing: 14) {
			ItemTile(item: item, size: 48)
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: item.title).writing(.title).accessibilityAddTraits(.isHeader)
				HStack(spacing: 14) {
					// Only what a browser opens. The address of a server has no link.
					if let website = item.website, !item.steps.contains(.address), let url = URL(string: "https://\(website)") {
						Button { openURL(url) } label: {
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
							Text(verbatim: vault.name).writing(.small).lineLimit(1).foregroundStyle(look.inkQuiet)
						}
					}
				}
			}
			Spacer(minLength: 0)
		}
	}
}

extension ItemCategory {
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
