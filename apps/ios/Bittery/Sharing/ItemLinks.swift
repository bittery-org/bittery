import SwiftUI

/// Every link that somebody has made for an Item: who may open it, how long, and who did.
struct ItemLinksView: View {
	let core: any CoreClient
	let item: ItemProjection
	let messages: Messages
	let onNew: () -> Void
	@State private var links: [ShareLinkSummary]?
	@State private var isAway = false
	@State private var revoked: LinkToRevoke?
	@Environment(\.dismiss) private var dismiss
	@Environment(\.usesDesktopServer) private var usesDesktopServer
	@Environment(\.look) private var look

	var body: some View {
		NavigationStack {
			ScrollView {
				VStack(alignment: .leading, spacing: 12) {
					if isAway {
						Text(.shareLinksFailed).writing(.row).foregroundStyle(look.inkSoft)
						Button { Task { await read() } } label: { Text(.tryAgain) }.bitteryButton()
					} else if let links {
						Text(links.isEmpty ? .shareLinksNone : .shareLinksIntro).writing(.row).foregroundStyle(look.inkSoft)
						VStack(spacing: 0) {
							ForEach(Array(links.enumerated()), id: \.element.id) { index, link in
								LinkLine(core: core, item: item, link: link, messages: messages) {
									revoked = LinkToRevoke(accountId: item.accountId, itemId: item.itemId, title: item.data.title, linkId: link.id)
								}
								.overlay(alignment: .top) { if index > 0 { look.line.frame(height: 1) } }
							}
						}
						if usesDesktopServer {
							Text(.privateLinksUnavailable).writing(.row).foregroundStyle(look.inkSoft)
						} else {
							Button(action: onNew) { Label { Text(.shareNewLink) } icon: { Sign(.lucideLink, size: 16) } }.bitteryButton(.normal, .wide)
						}
					} else {
						HStack(spacing: 12) {
							Spinner()
							Text(.shareLinksLoading).writing(.row)
						}
						.foregroundStyle(look.inkSoft)
					}
				}
				.padding(.horizontal, 20)
				.padding(.vertical, 12)
				.frame(maxWidth: .infinity, alignment: .leading)
			}
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(.itemShareHistory))
			.navigationBarTitleDisplayMode(.inline)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { dismiss() } label: { Image(.lucideX) }.accessibilityLabel(Text(.uiClose))
				}
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.revoking($revoked, core: core, messages: messages) { _ in Task { await read() } }
		.showingMessages()
		.task { await read() }
		.bitteryLook()
	}

	private func read() async {
		isAway = false
		switch await core.request(.listItemShareLinks(accountId: item.accountId, itemId: item.itemId)) {
		case .succeeded(.itemShareLinks(_, _, _, let links)): self.links = links
		default: isAway = true
		}
	}
}

private struct LinkLine: View {
	let core: any CoreClient
	let item: ItemProjection
	let link: ShareLinkSummary
	let messages: Messages
	let onRevoke: () -> Void
	@State private var isOpen = false
	@State private var accesses: [ShareAccessLog]?
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(link.whoMay).writing(.row.medium)
			Text(verbatim: facts).writing(.small).foregroundStyle(look.inkSoft)
			HStack(spacing: 16) {
				Button { isOpen.toggle() } label: {
					HStack(spacing: 4) {
						Text(.shareAccesses).writing(.small)
						Sign(.lucideChevronDown, size: 14).rotationEffect(.degrees(isOpen ? 180 : 0))
					}
					.foregroundStyle(look.inkSoft)
					.frame(minHeight: 44)
					.contentShape(.rect)
				}
				.accessibilityAddTraits(isOpen ? .isSelected : [])
				if link.status == .active {
					Button(action: onRevoke) {
						Text(.shareRevoke).writing(.small.medium).foregroundStyle(look.dangerInk).frame(minHeight: 44).contentShape(.rect)
					}
				}
			}
			.buttonStyle(PressedStyle())
			if isOpen { log.padding(.bottom, 12) }
		}
		.padding(.top, 10)
		.foregroundStyle(link.status == .active ? look.ink : look.inkSoft)
		.task(id: isOpen) { if isOpen { await read() } }
	}

	private var log: some View {
		VStack(alignment: .leading, spacing: 6) {
			if let accesses {
				if accesses.isEmpty { Text(.shareAccessesNone) }
				ForEach(accesses, id: \.id) { access in
					Text(access.success ? .shareAccessOk : .shareAccessNo).fontWeight(.medium).foregroundStyle(access.success ? look.ink : look.dangerInk)
						+ Text(verbatim: " " + [dayAndTime(access.accessedAt), access.accessedByEmail].compactMap(\.self).joined(separator: ", "))
				}
			} else {
				Text(.shareAccessesLoading)
			}
		}
		.writing(.small)
		.foregroundStyle(look.inkSoft)
		.padding(.horizontal, 16)
		.padding(.vertical, 12)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.well, look.shadowWell)
	}

	private var facts: String {
		let words: [LocalizedStringResource?] = [
			link.validity(), link.opened, link.isOneTimeUse ? .shareOnceWord : nil, .shareMadeOn(date: dayAndTime(link.createdAt)),
		]
		return words.compactMap { $0.map { String(localized: $0) } }.joined(separator: ", ")
	}

	private func read() async {
		switch await core.request(.listShareAccessLogs(accountId: item.accountId, itemId: item.itemId, linkId: link.id)) {
		case .succeeded(.shareAccessLogs(_, _, let logs)): accesses = logs
		case .failed(let error):
			messages.problem(error.text)
			isOpen = false
		case .succeeded: isOpen = false
		}
	}

	private func dayAndTime(_ text: String) -> String { moment(text)?.formatted(date: .abbreviated, time: .shortened) ?? "" }
}
