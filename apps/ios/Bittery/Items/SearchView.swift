import SwiftUI

/// What stands in place of the page while somebody types.
struct SearchView: View {
	let model: SearchModel
	let ways: ItemPlacesProjection?
	let vaultId: String?
	let onOpen: (String) -> Void
	let onPlace: (ItemPlace) -> Void
	let onTrash: () -> Void
	let rows: Namespace.ID
	@Environment(\.look) private var look

	var body: some View {
		ScrollView {
			if let found = model.found {
				if found.isEmpty {
					EmptyPlace(sign: .lucideSearch, title: .searchNothing(query: model.foundFor), text: .searchNothingText)
				} else {
					LazyVStack(alignment: .leading, spacing: 0) {
						if found.isPlaceMeant { places(found) }
						if vaultId != nil {
							hits(found.here, title: .searchIn(vault: vault(vaultId)?.name ?? ""), count: found.hereCount, isInVault: true)
							hits(found.elsewhere, title: .searchElsewhere, count: found.elsewhereCount)
						} else {
							let count = found.elsewhereCount
							hits(found.elsewhere, title: count == 1 ? .itemsCountOne : .itemsCount(count: "\(count)"), count: count)
						}
						if !found.isPlaceMeant { places(found) }
						if !found.near.isEmpty {
							section(.searchDidYouMean(query: model.foundFor)) { items(found.near.map { ItemHit(item: $0) }) }
						}
						if !found.deleted.isEmpty { section(.searchDeleted) { deleted(found.deleted) } }
					}
					.padding(.horizontal, 16)
					.padding(.bottom, 24)
				}
			}
		}
		.scrollDismissesKeyboard(.immediately)
		.task(id: model.query) { await model.search(in: vaultId) }
		.onChange(of: model.found) { _, found in
			guard let found else { return }
			let count = found.hereCount + found.elsewhereCount
			AccessibilityNotification.Announcement(String(localized: count == 1 ? .searchFoundOne : .searchFound(count: "\(count)"))).post()
		}
	}

	private func vault(_ id: String?) -> VaultProjection? { ways?.vaults.first { $0.vaultId == id } }

	private func section(_ title: LocalizedStringResource, @ViewBuilder content: () -> some View) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(title).writing(.tiny.medium).foregroundStyle(look.inkQuiet).accessibilityAddTraits(.isHeader)
				.padding(.horizontal, Sizes.spacingInset)
				.padding(.top, 16)
				.padding(.bottom, 6)
			content()
		}
	}

	@ViewBuilder
	private func hits(_ hits: [ItemHit], title: LocalizedStringResource, count: Int, isInVault: Bool = false) -> some View {
		if !hits.isEmpty {
			section(title) {
				items(hits, isInVault: isInVault)
				if count > hits.count {
					Text(.searchMore(count: "\(count - hits.count)")).writing(.row).foregroundStyle(look.inkSoft)
						.padding(.horizontal, Sizes.spacingInset)
						.padding(.top, 12)
				}
			}
		}
	}

	private func items(_ hits: [ItemHit], isInVault: Bool = false) -> some View {
		ForEach(Array(hits.enumerated()), id: \.element.item.itemId) { index, hit in
			ItemRow(
				item: hit.item, vault: isInVault ? nil : vault(hit.item.vaultId), marked: model.found?.marked ?? "", reason: hit.reason
			) { onOpen(hit.item.itemId) }
			.matchedTransitionSource(id: hit.item.itemId, in: rows)
			.overlay(alignment: .top) { if index > 0 { RowLine() } }
			.background { Paper(isFirst: index == 0, isLast: index == hits.count - 1) }
		}
	}

	@ViewBuilder private func places(_ found: ItemSearchResult) -> some View {
		if !found.vaults.isEmpty || !found.tags.isEmpty {
			section(found.vaults.isEmpty ? .tags : found.vaults.count == 1 ? .vault : .vaults) {
				VStack(spacing: 0) {
					ForEach(found.vaults, id: \.vaultId) { hit in
						if let vault = vault(hit.vaultId) {
							place(vault.name, note: hit.itemCount == 1 ? .itemsCountOne : .itemsCount(count: "\(hit.itemCount)")) {
								VaultSign(vault: vault, size: Sizes.spacingTile, isTile: true)
							} action: { onPlace(.vault(vaultId: vault.vaultId)) }
						}
					}
					ForEach(found.tags, id: \.self) { tag in
						place(tag, note: nil) {
							TagDot(color: ways?.tags.first { $0.name == tag }?.color ?? 0).frame(width: Sizes.spacingTile)
						} action: { onPlace(.tag(tag: tag)) }
					}
				}
				.surface(.box, look.paper, look.shadowPaper)
			}
		}
	}

	private func place(
		_ name: String, note: LocalizedStringResource?, @ViewBuilder sign: () -> some View, action: @escaping () -> Void
	) -> some View {
		Button(action: action) {
			HStack(spacing: Sizes.spacingMid) {
				sign()
				VStack(alignment: .leading, spacing: 0) {
					FoundText(text: name, marked: model.foundFor).writing(.row.medium)
					if let note { Text(note).writing(.small).foregroundStyle(look.inkSoft) }
				}
				Spacer()
				Sign(.lucideChevronRight, size: 14).foregroundStyle(look.inkQuiet)
			}
			.padding(.horizontal, Sizes.spacingInset)
			.frame(minHeight: Sizes.spacingRow)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
	}

	private func deleted(_ items: [ListedItem]) -> some View {
		VStack(spacing: 0) {
			ForEach(items, id: \.itemId) { item in
				Button(action: onTrash) {
					HStack(spacing: Sizes.spacingMid) {
						ItemTile(item: item).opacity(0.6)
						FoundText(text: item.title, marked: model.foundFor).writing(.row.medium)
						Spacer()
						Sign(.lucideTrash2, size: 14).foregroundStyle(look.inkQuiet)
					}
					.padding(.horizontal, Sizes.spacingInset)
					.frame(minHeight: Sizes.spacingRow)
					.contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
			}
		}
		.surface(.box, look.paper, look.shadowPaper)
	}
}
