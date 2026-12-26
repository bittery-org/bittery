import SwiftUI

/// Which Vault this is, who sees it, and what can be done with it.
struct VaultHead: View {
	private enum Asking: Identifiable {
		case share, unshare, delete
		var id: Self { self }
	}

	let vault: VaultProjection
	/// This Device cannot open anything in it.
	let isClosed: Bool
	/// Who is looking.
	let me: String
	let deeds: VaultDeeds
	let onEdit: () -> Void
	let onMembers: () -> Void
	/// After it is gone.
	let onLeave: () -> Void
	@State private var asking: Asking?
	/// What is deleted with the Vault, before somebody is asked.
	@State private var goes: VaultDeeds.Goes?
	/// Whoever has opened a Vault for others wants to choose them next.
	@State private var wantsMembers = false
	/// Another key could come while somebody is on the phone, and nobody has asked about that one.
	@State private var askedKey: AskedKey?
	@Environment(\.look) private var look

	private struct AskedKey: Identifiable { let id: String }

	var body: some View {
		VStack(alignment: .leading, spacing: 12) {
			HStack(spacing: 14) {
				VaultTile(look: VaultLook(vault), imageUrl: vault.imageUrl)
				if vault.isWaiting {
					HStack(spacing: 6) {
						Sign(.lucideClock, size: 14)
						Text(.vaultsDetailItemsStatusPending).writing(.small)
					}
					.foregroundStyle(look.inkQuiet)
					.frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
					.accessibilityElement(children: .combine)
				} else {
					Button(action: onMembers) {
						HStack(spacing: 2) {
							Text(vault.seenBy).writing(.small).lineLimit(1)
							Sign(.lucideChevronRight, size: 14)
						}
						.foregroundStyle(look.inkQuiet)
						.frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
						.contentShape(.rect)
					}
					.buttonStyle(PressedStyle())
				}
				if let shortForm = vault.shortForm { Text(verbatim: shortForm).writing(.small.medium).foregroundStyle(look.inkQuiet) }
				more
			}
			.padding(.horizontal, 28)
			if let keyId = vault.unconfirmedKeyId { keyNotice(keyId) }
			if vault.keyRotationDue, vault.isManaged { rotation }
			if isClosed {
				EmptyPlace(sign: .lucideLock, title: .vaultClosed, text: .vaultClosedText) {
					Button(action: onMembers) { Text(.membersLook) }.bitteryButton(.normal, .big)
				}
			}
		}
		.padding(.top, 8)
		.question(
			isPresented: Binding { asking != nil } set: { if !$0 { asking = nil } },
			onDismiss: {
				if wantsMembers { onMembers() }
				wantsMembers = false
			}
		) { question }
		.sheet(item: $askedKey) { KeyTalk(vault: vault, keyId: $0.id, me: me, deeds: deeds) }
	}

	private var more: some View {
		Menu {
			if vault.isManaged { Button(action: onEdit) { Label { Text(.itemEdit) } icon: { Image(.lucidePencil) } } }
			Button(action: onMembers) { Label { Text(.members) } icon: { Image(.lucideUsers) } }
			if vault.isOwned, !vault.isShared { Button { asking = .share } label: { Label { Text(.vaultShare) } icon: { Image(.lucideUserPlus) } } }
			if vault.isOwned, vault.isShared, vault.peopleCount == 1 {
				Button { asking = .unshare } label: { Label { Text(.vaultUnshare) } icon: { Image(.lucideLock) } }
			}
			if vault.isOwned {
				Divider()
				Button(role: .destructive) { Task { await askToDelete() } } label: { Label { Text(.vaultDelete) } icon: { Image(.lucideTrash2) } }
			}
		} label: {
			Sign(.lucideEllipsis).foregroundStyle(look.ink).frame(width: 44, height: 44).contentShape(.rect)
		}
		.tint(look.ink)
		.padding(.trailing, -12)
		.accessibilityLabel(Text(.vaultMore))
	}

	@ViewBuilder private var question: some View {
		let isBusy = deeds.isBusy(vault.vaultId)
		switch asking {
		case .share: ShareVaultQuestion(vault: vault, deeds: deeds, onShared: { wantsMembers = true })
		case .unshare:
			Question(
				title: .vaultUnshareTitle(vault: vault.name), text: .vaultUnshareText, confirm: .vaultUnshare, cancel: .cancel,
				busy: isBusy ? .formSaving : nil, onConfirm: { Task { if await deeds.share(vault, false) { asking = nil } } }
			) {}
		case .delete:
			Question(
				title: .vaultDeleteTitle(vault: vault.name), text: "\(goes?.sentence(for: vault.peopleCount) ?? "") \(String(localized: .cannotBeUndone))", confirm: .vaultDelete,
				cancel: .cancel, isDangerous: true, busy: isBusy ? .vaultDeleting : nil,
				onConfirm: {
					Task {
						// With more in it by now, the person reads the new numbers first.
						guard let goes, await deeds.delete(vault, goes) else { return await askToDelete() }
						asking = nil
						onLeave()
					}
				}
			) {}
		case nil: EmptyView()
		}
	}

	/// Nobody is asked before Core has counted, also what lies in the Trash and what does not open here.
	private func askToDelete() async {
		guard let goes = await deeds.goesWith(vault) else { return }
		(self.goes, asking) = (goes, .delete)
	}

	/// Bittery could not check who made the new key. Until somebody has asked, nothing is saved here.
	private func keyNotice(_ keyId: String) -> some View {
		let (isRefused, isOthers) = (deeds.memory.isRefused(keyId), vault.unconfirmedKeyReason == .notMadeByYou)
		return VaultNotice(
			sign: .lucideKeyRound, title: isRefused ? .keyNoticeRefused : isOthers ? .keyOwnNotice : .keyNoticeNew,
			text: isRefused ? .keyNoticeRefusedText : isOthers ? .keyOwnNoticeText : vault.host.map { .keyNoticeNewText(name: firstName($0)) } ?? .keyNoticeNewTextSomebody
		) {
			Button { askedKey = AskedKey(id: keyId) } label: { Text(isRefused ? .keyNoticeAskAgain : .keyNoticeAsk) }.bitteryButton(.main, .wide)
		}
	}

	/// Somebody lost access, and the Vault needs a new key.
	@ViewBuilder private var rotation: some View {
		let strangers = deeds.memory.strangers(in: vault)
		if strangers.isEmpty {
			VaultNotice(sign: .lucideKeyRound, title: .vaultKeyNoticeTitle, text: .vaultKeyNoticeDescription) {
				Button { Task { await deeds.replaceKey(of: vault, onLook: onMembers) } } label: { Text(.vaultKeyNoticeActionReplace) }
					.bitteryButton(.main, .wide, busy: deeds.isBusy(vault.vaultId) ? .vaultKeyNoticeActionReplacing : nil)
			}
		} else {
			VaultNotice(sign: .lucideUserPlus, title: .membersStrangers(people: peopleWord(strangers.map(\.name))), text: .membersStrangersFirst) {
				Button(action: onMembers) { Text(.membersLook) }.bitteryButton(.main, .wide)
			}
		}
	}
}

/// Something about a whole Vault that somebody has to do.
struct VaultNotice<Actions: View>: View {
	let sign: ImageResource
	let title: LocalizedStringResource
	let text: LocalizedStringResource?
	@ViewBuilder let actions: () -> Actions
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 12) {
			HStack(alignment: .top, spacing: 12) {
				Sign(sign).foregroundStyle(look.inkSoft).padding(.top, 2)
				VStack(alignment: .leading, spacing: 2) {
					Text(title).writing(.row.medium).accessibilityAddTraits(.isHeader)
					if let text { Text(text).writing(.small).foregroundStyle(look.inkSoft) }
				}
			}
			actions()
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.background { Paper(isFirst: true, isLast: true) }
		.padding(.horizontal, 16)
	}
}

struct ShareVaultQuestion: View {
	let vault: VaultProjection
	let deeds: VaultDeeds
	var onShared: () -> Void = {}
	@Environment(\.dismiss) private var dismiss

	var body: some View {
		Question(
			title: .vaultShareTitle(vault: vault.name), text: .vaultShareText, confirm: .vaultShare, cancel: .cancel,
			busy: deeds.isBusy(vault.vaultId) ? .formSaving : nil,
			onConfirm: {
				Task {
					guard await deeds.share(vault, true) else { return }
					onShared()
					dismiss()
				}
			}
		) {}
	}
}

/// Asks whether the person who looks after the Vault has made its new key, or who gave somebody a Vault of their own.
struct KeyTalk: View {
	let vault: VaultProjection
	let keyId: String
	let me: String
	let deeds: VaultDeeds
	@State private var hasRefused = false
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	var body: some View {
		BottomSheet {
			HStack(spacing: 8) {
				Avatar(name: me, size: 44)
				Sign(hasRefused ? .lucideX : .lucideKeyRound).foregroundStyle(hasRefused ? look.dangerInk : look.inkSoft)
					.frame(width: 36, height: 36).background(look.quiet, in: .circle)
				Avatar(name: vault.host ?? "?", size: 44)
			}
			.accessibilityHidden(true)
			.padding(.bottom, 16)
			if hasRefused { refused } else { asked }
		}
		.interactiveDismissDisabled(deeds.isBusy(vault.vaultId))
	}

	private struct Words { let title, text, yes, no, refused, tell, tellText: LocalizedStringResource }

	private var words: Words {
		let name = vault.name
		if vault.unconfirmedKeyReason == .notMadeByYou {
			return Words(
				title: .keyOwnTitle(vault: name), text: .keyOwnText, yes: .keyOwnYes, no: .keyOwnNo, refused: .keyOwnRefusedText,
				tell: .keyOwnNewVault, tellText: .keyOwnNewVaultText)
		}
		guard let host = vault.host.map(firstName) else {
			return Words(
				title: .keyTalkTitleSomebody, text: .keyTalkTextSomebody(vault: name), yes: .keyTalkYesSomebody, no: .keyTalkNoSomebody,
				refused: .keyTalkRefusedText(vault: name), tell: .keyTalkTellSomebody, tellText: .keyTalkTellTextSomebody)
		}
		return Words(
			title: .keyTalkTitle(name: host), text: .keyTalkText(vault: name, name: host), yes: .keyTalkYes(name: host), no: .keyTalkNo(name: host),
			refused: .keyTalkRefusedText(vault: name), tell: .keyTalkTell(name: host), tellText: .keyTalkTellText(name: host))
	}

	@ViewBuilder private var asked: some View {
		let isBusy = deeds.isBusy(vault.vaultId)
		Text(words.title).writing(.lead).accessibilityAddTraits(.isHeader)
		Text(words.text).writing(.row).foregroundStyle(look.inkSoft)
			.padding(.top, 6)
			.padding(.bottom, 20)
		VStack(spacing: 8) {
			Button { Task { if await deeds.confirmKey(keyId, of: vault) { dismiss() } } } label: { Text(words.yes) }
				.bitteryButton(.normal, .wide, busy: isBusy ? .formSaving : nil)
			Button {
				deeds.memory.refuse(keyId)
				hasRefused = true
			} label: { Text(words.no) }
			.bitteryButton(.normal, .wide).disabled(isBusy)
			Button { dismiss() } label: { Text(.later) }.bitteryButton(.quiet, .wide).disabled(isBusy)
		}
	}

	@ViewBuilder private var refused: some View {
		Text(.keyTalkRefusedTitle).writing(.lead).accessibilityAddTraits(.isHeader)
		Text(words.refused).writing(.row).foregroundStyle(look.inkSoft).padding(.top, 6)
		VStack(alignment: .leading, spacing: 2) {
			Text(words.tell).writing(.row.medium)
			Text(words.tellText).writing(.small).foregroundStyle(look.inkSoft)
		}
		.padding(.vertical, 20)
		Button { dismiss() } label: { Text(.understood) }.bitteryButton(.main, .wide)
	}
}

/// Some Items would be lost with the new key. The page that asked for it may be gone by now.
struct UnreadableQuestion: View {
	let unreadable: UnreadableItems
	let deeds: VaultDeeds

	var body: some View {
		Question(
			title: .vaultKeyUnreadableTitle,
			text: unreadable.count == 1
				? .vaultKeyUnreadableDescriptionSingle : .vaultKeyUnreadableDescriptionPlural(count: "\(unreadable.count)"),
			confirm: .vaultKeyUnreadableActionConfirm, cancel: .vaultKeyUnreadableActionCancel, isDangerous: true,
			onConfirm: {
				deeds.unreadable = nil
				Task { await deeds.replaceKey(of: unreadable.vault, leaving: unreadable.count, onLook: unreadable.onLook) }
			}
		) {}
	}
}
