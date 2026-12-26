import SwiftUI

/// The ways into the list: all of it, the favourites, one Vault, one tag.
struct Filters: View {
	private static let mostRecent = 6
	private static let mostTags = 5
	let place: ItemPlace
	let ways: ItemPlacesProjection?
	let onChoose: (ItemPlace) -> Void
	let onNewVault: () -> Void
	@State private var choosesVault = false
	/// iOS shows no sheet while another one goes.
	@State private var wantsNewVault = false
	@State private var choosesTag = false
	@Namespace private var sheets

	var body: some View {
		ScrollView(.horizontal) {
			HStack(spacing: 4) {
				Filter(text: .all, isChosen: place == .everything) { onChoose(.everything) }
				Filter(text: .favorites, isChosen: place == .favorites) { onChoose(.favorites) }
				Filter(text: .vault, isChosen: vaultId != nil, opens: true, action: { choosesVault = true }) {
					if let vault { VaultSign(vault: vault) }
				}
				.matchedTransitionSource(id: "vault", in: sheets)
				Filter(text: .tag, isChosen: tag != nil, opens: true, action: { choosesTag = true }) {
					if let color { TagDot(color: color) }
				}
				.disabled(ways?.tags.isEmpty != false)
				.matchedTransitionSource(id: "tag", in: sheets)
			}
			.padding(.horizontal, 16)
		}
		.scrollIndicators(.hidden)
		.scrollClipDisabled()
		// A filter is higher to the finger than it looks.
		.padding(.vertical, -4)
		.sheet(
			isPresented: $choosesVault,
			onDismiss: {
				if wantsNewVault { onNewVault() }
				wantsNewVault = false
			}
		) {
			Chooser(
				title: .vaultOpen, ask: .vaultFind, choices: vaults.map { Choice(id: $0.vaultId, label: $0.name, alias: $0.shortForm, detail: $0.isWaiting ? String(localized: .vaultWaits) : nil) },
				first: Array((ways?.recentVaultIds ?? []).prefix(Self.mostRecent)), chosen: vaultId,
				onChoose: { onChoose(.vault(vaultId: $0)) }, new: (.vaultNew, { wantsNewVault = true })
			) { id in if let vault = vaults.first(where: { $0.vaultId == id }) { VaultSign(vault: vault, size: 18) } }
			.growing(from: "vault", in: sheets)
		}
		.sheet(isPresented: $choosesTag) {
			let tags = ways?.tags ?? []
			Chooser(
				title: .tagChoose, ask: .tagFind,
				choices: tags.map { Choice(id: $0.name, label: $0.name) }.sorted { $0.label.localizedStandardCompare($1.label) == .orderedAscending },
				first: tags.prefix(Self.mostTags).map(\.name), firstLabel: .usedOften, chosen: tag, onChoose: { onChoose(.tag(tag: $0)) }
			) { name in if let tag = tags.first(where: { $0.name == name }) { TagDot(color: tag.color) } }
			.growing(from: "tag", in: sheets)
		}
	}

	private var vaults: [VaultProjection] { ways?.vaults ?? [] }
	private var vaultId: String? { if case .vault(let id) = place { id } else { nil } }
	private var vault: VaultProjection? { vaults.first { $0.vaultId == vaultId } }
	private var tag: String? { if case .tag(let tag) = place { tag } else { nil } }
	private var color: Int? { ways?.tags.first { $0.name == tag }?.color }
}

private struct Filter<ChosenSign: View>: View {
	let text: LocalizedStringResource
	let isChosen: Bool
	var opens = false
	let action: () -> Void
	@ViewBuilder let sign: () -> ChosenSign
	@Environment(\.look) private var look
	@Environment(\.isEnabled) private var isEnabled

	var body: some View {
		Button(action: action) {
			HStack(spacing: 6) {
				sign()
				Text(text).writing(isChosen ? .small.medium : .small.quiet).lineLimit(1)
				if opens { Sign(.lucideChevronDown, size: 14) }
			}
			.foregroundStyle(isChosen ? look.ink : look.inkSoft)
			.padding(.horizontal, 12)
			.frame(minHeight: 36)
			.background { if isChosen { Color.clear.surface(.capsule, look.key, look.shadowKey) } }
			.frame(minHeight: 44)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		.opacity(isEnabled ? 1 : 0.45)
		.accessibilityAddTraits(isChosen ? .isSelected : [])
	}
}

extension Filter where ChosenSign == EmptyView {
	init(text: LocalizedStringResource, isChosen: Bool, action: @escaping () -> Void) {
		self.init(text: text, isChosen: isChosen, action: action) { EmptyView() }
	}
}
