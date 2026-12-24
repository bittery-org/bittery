import SwiftUI

/// The Items of a place in groups. Each opens out of its row.
struct ItemsView: View {
	/// So few are in sight at once, and nobody has to sort them.
	private static let worthSorting = 4
	let model: ItemsModel
	let onOpen: (String) -> Void
	let onOpenVault: (String) -> Void
	let rows: Namespace.ID
	@Environment(\.look) private var look

	var body: some View {
		ScrollView {
			if let list = model.list {
				LazyVStack(alignment: .leading, spacing: 0, pinnedViews: .sectionHeaders) {
					if model.count > Self.worthSorting { sortLine(list) } else { Color.clear.frame(height: 12) }
					ForEach(Array(list.sections.enumerated()), id: \.offset) { index, section in
						Section { rows(of: section) } header: {
							if let heading = section.heading { header(heading, isFirstUnused: index > 0 && index == list.usedSections) }
						}
					}
					if list.unreadable > 0 { Unreadable(count: list.unreadable).padding(.top, 12) }
				}
				.padding(.horizontal, 16)
				.padding(.bottom, 24)
			} else {
				LoadingRows().surface(.box, look.paper, look.shadowPaper).padding(.horizontal, 16).padding(.top, 36)
			}
		}
		.scrollDismissesKeyboard(.immediately)
		.scrollDisabled(model.list == nil)
	}

	private func sortLine(_ list: ItemListProjection) -> some View {
		HStack {
			let hasHeadings = list.sections.contains { $0.heading != nil }
			Text(model.count == 1 ? .itemsCountOne : .itemsCount(count: "\(model.count)")).writing(.tiny.medium.tabular)
				.padding(.leading, Sizes.spacingInset)
				.opacity(hasHeadings ? 0 : 1)
			Spacer()
			Menu {
				Picker(selection: Binding { list.sorting } set: { model.choose($0) }) {
					ForEach(model.sortings, id: \.self) { Text($0.label).tag($0) }
				} label: { Text(.sort) }
			} label: {
				HStack(spacing: 6) {
					Text(list.sorting.label).writing(.small)
					Sign(.lucideChevronDown, size: 14)
				}
				.padding(.horizontal, 10)
				.frame(minHeight: 44)
				.contentShape(.rect)
			}
			.accessibilityLabel(Text(.sortCurrent(sorting: String(localized: list.sorting.label))))
		}
		.foregroundStyle(look.inkQuiet)
	}

	@ViewBuilder private func header(_ heading: ItemHeading, isFirstUnused: Bool) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			if isFirstUnused, case .inVault = heading {
				Text(.vaultsOthers).writing(.tiny.medium).foregroundStyle(look.inkQuiet).padding(.top, 20)
					.padding(.horizontal, Sizes.spacingInset)
			}
			if case .inVault(let id) = heading, let vault = model.vault(id) {
				Button { onOpenVault(id) } label: {
					HStack(spacing: 10) {
						VaultSign(vault: vault, size: 18)
						Text(verbatim: vault.name).writing(.lead.strong).lineLimit(1)
						Sign(.lucideChevronRight, size: 14).foregroundStyle(look.inkQuiet)
					}
					.padding(.horizontal, Sizes.spacingInset)
					.frame(minHeight: 44)
					.contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
			} else {
				Text(heading.text).writing(.small.strong).foregroundStyle(look.inkSoft)
					.padding(.horizontal, Sizes.spacingInset)
					.frame(minHeight: 44)
			}
		}
		.accessibilityAddTraits(.isHeader)
		.frame(maxWidth: .infinity, alignment: .leading)
		.background {
			LinearGradient(stops: [.init(color: look.page, location: 0.8), .init(color: look.page.opacity(0), location: 1)], startPoint: .top, endPoint: .bottom)
				.padding(.horizontal, -16)
		}
	}

	private func rows(of section: ItemSection) -> some View {
		// Lazy, so that 1,500 Items cost nothing until they are near the screen.
		ForEach(Array(section.items.enumerated()), id: \.element.itemId) { index, item in
			ItemRow(item: item, vault: vault(of: item, in: section)) { onOpen(item.itemId) }
				.matchedTransitionSource(id: item.itemId, in: rows)
				.overlay(alignment: .top) { if index > 0 { RowLine() } }
				.background { Paper(isFirst: index == 0, isLast: index == section.items.count - 1) }
		}
	}

	private func vault(of item: ListedItem, in section: ItemSection) -> VaultProjection? {
		if model.isInVault { return nil }
		if case .inVault? = section.heading { return nil }
		return model.vault(item.vaultId)
	}
}

/// One row of the sheet under a list, so that a long one need not be there as a whole.
struct Paper: View {
	let isFirst: Bool
	let isLast: Bool
	@Environment(\.look) private var look

	var body: some View {
		let shape = UnevenRoundedRectangle(
			topLeadingRadius: isFirst ? Sizes.radiusBox : 0, bottomLeadingRadius: isLast ? Sizes.radiusBox : 0,
			bottomTrailingRadius: isLast ? Sizes.radiusBox : 0, topTrailingRadius: isFirst ? Sizes.radiusBox : 0)
		if !look.shadowPaper.isEmpty {
			// The edge goes around all of them, and the soft shadow is only below the last.
			shape.fill(look.paper)
				.background { if isLast { shape.fill(look.paper).shadow(color: .black.opacity(0.06), radius: 10, y: 8) } }
				.overlay {
					Rectangle().fill(.clear).overlay { shape.stroke(oklch(0.2, 0.02, 285, 0.09), lineWidth: 1) }
						.padding(.top, isFirst ? -1 : 0).padding(.bottom, isLast ? -1 : 0)
						.mask { Rectangle().padding(.init(top: isFirst ? -1 : 1, leading: -1, bottom: isLast ? -1 : 0, trailing: -1)) }
				}
		}
	}
}

/// Items of which only the existence is known.
private struct Unreadable: View {
	let count: Int
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 0) {
			ForEach(0..<count, id: \.self) { _ in
				HStack(spacing: Sizes.spacingMid) {
					Sign(.lucideTriangleAlert).frame(width: Sizes.spacingTile)
					Text(.vaultsDetailItemsUnreadable).writing(.row)
					Spacer()
				}
				.foregroundStyle(look.inkSoft)
				.padding(.horizontal, Sizes.spacingInset)
				.frame(minHeight: Sizes.spacingRow)
			}
		}
		.surface(.box, look.paper, look.shadowPaper)
	}
}
