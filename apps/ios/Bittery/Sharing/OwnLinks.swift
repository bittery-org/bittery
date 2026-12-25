import SwiftUI

/// Every link that this person has made and that still opens something, over all Vaults.
struct OwnLinksView: View {
	let core: any CoreClient
	let accountId: String
	let messages: Messages
	@State private var links: [OwnShareLink]?
	@State private var problem: RuntimeErrorCode?
	@State private var items: [String: ListedItem] = [:]
	@State private var revoked: LinkToRevoke?
	@Environment(\.look) private var look

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				if let problem {
					EmptyPlace(sign: .lucideWifiOff, title: .linksNotHere, text: problem == .connectionRequired ? .shareLinksFailed : problem.text) {
						Button { Task { await read() } } label: { Text(.tryAgain) }.bitteryButton(.normal, .big)
					}
				} else if let links {
					if links.isEmpty { EmptyPlace(sign: .lucideLink, title: .linksNothing) } else { rows(links) }
				} else {
					LoadingRows()
				}
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.refreshable { await read() }
		.navigationTitle(Text(.itemShareHistory))
		.navigationBarTitleDisplayMode(.inline)
		.revoking($revoked, core: core, messages: messages) { id in links?.removeAll { $0.link.id == id } }
		.task { await read() }
		.task {
			await core.watch(.itemList(accountId: accountId, place: .everything, sorting: .byName, utcOffsetMinutes: 0)) {
				guard case .itemList(let list)? = $0 else { return items = [:] }
				items = Dictionary(list.sections.flatMap(\.items).map { ($0.itemId, $0) }) { first, _ in first }
			}
		}
	}

	private func read() async {
		problem = nil
		switch await core.request(.listOwnShareLinks(accountId: accountId)) {
		case .succeeded(.ownShareLinks(let links)): self.links = links
		case .failed(let error): problem = error.code
		case .succeeded: problem = .invariantViolation
		}
	}

	private func rows(_ links: [OwnShareLink]) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(.shareLinksIntro).writing(.tiny).foregroundStyle(look.inkQuiet).padding(.horizontal, Sizes.spacingInset).padding(.vertical, 8)
			LazyVStack(spacing: 0) {
				ForEach(Array(links.enumerated()), id: \.element.link.id) { index, link in
					row(link)
						.overlay(alignment: .top) { if index > 0 { RowLine() } }
						.background { Paper(isFirst: index == 0, isLast: index == links.count - 1) }
				}
			}
		}
	}

	private func row(_ each: OwnShareLink) -> some View {
		let title = each.item.map { $0.title.isEmpty ? String(localized: .untitled) : $0.title } ?? String(localized: .linksItemAway)
		let facts: [LocalizedStringResource?] = [each.link.validity(), each.link.opened, each.link.isOneTimeUse ? .shareOnceWord : nil]
		return HStack(spacing: Sizes.spacingMid) {
			if let item = items[each.itemId] { ItemTile(item: item) }
			else { Sign(.lucideLink).foregroundStyle(look.inkQuiet).frame(width: Sizes.spacingTile, height: Sizes.spacingTile) }
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: title).writing(.row.medium).lineLimit(1)
				if let vault = each.item?.vaultName { Text(verbatim: vault).writing(.small).foregroundStyle(look.inkSoft).lineLimit(1) }
				Text(each.link.whoMay).writing(.small).foregroundStyle(look.inkSoft).lineLimit(1)
				Text(verbatim: facts.compactMap { $0.map { String(localized: $0) } }.joined(separator: ", ")).writing(.tiny).foregroundStyle(look.inkQuiet)
			}
			.accessibilityElement(children: .combine)
			Spacer(minLength: 0)
			Button { revoked = LinkToRevoke(accountId: accountId, itemId: each.itemId, title: title, linkId: each.link.id) } label: { Text(.shareRevoke) }
				.bitteryButton(.quiet)
				.accessibilityLabel(Text(.shareRevokeNamed(title: title)))
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 10)
	}
}
