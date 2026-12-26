import SwiftUI

/// An Item in a list. Nobody has to open it to sign in.
struct ItemRow: View {
	let item: ListedItem
	/// Missing where its name stands above the list already.
	let vault: VaultProjection?
	/// What was searched for. These letters are bright.
	var marked = ""
	/// Why it was found, if not even its name says so.
	var reason: HitReason?
	let onOpen: () -> Void
	@Environment(\.look) private var look
	@Environment(\.dynamicTypeSize) private var typeSize

	var body: some View {
		HStack(spacing: 4) {
			Button(action: onOpen) {
				HStack(spacing: Sizes.spacingMid) {
					ItemTile(item: item)
					VStack(alignment: .leading, spacing: 0) {
						HStack(spacing: 6) {
							FoundText(text: title, marked: marked).writing(.row.medium).lineLimit(typeSize.isAccessibilitySize ? 3 : 1)
							if item.favorite {
								Image(systemName: "star.fill").font(.system(size: 10)).foregroundStyle(look.inkQuiet)
									.accessibilityLabel(Text(.itemFavorite))
							}
							if item.status == .pending { Sign(.lucideClock, size: 12).foregroundStyle(look.inkQuiet) }
						}
						second
					}
					.frame(maxWidth: .infinity, alignment: .leading)
				}
				.frame(minHeight: Sizes.spacingRow)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			.accessibilityElement(children: .combine)
			QuickCopies(item: item, vault: vault)
		}
		.padding(.horizontal, Sizes.spacingInset)
	}

	private var title: String { item.title.isEmpty ? String(localized: .untitled) : item.title }

	/// Many Items are called the same and differ only in their Vault. So its name keeps a place, and the detail gives way.
	private var second: some View {
		Group {
			if typeSize.isAccessibilitySize {
				VStack(alignment: .leading, spacing: 2) {
					about
					place { Text(verbatim: $0.name) }
				}
				.lineLimit(3)
			} else {
				ViewThatFits(in: .horizontal) {
					HStack(spacing: 10) {
						about.fixedSize()
						place { Text(verbatim: $0.name).fixedSize() }
					}
					HStack(spacing: 10) {
						about.frame(minWidth: 72, idealWidth: 72, alignment: .leading)
						place { Text(verbatim: $0.short).fixedSize() }.layoutPriority(1)
					}
					// Of a long name the end often says which one it is.
					HStack(spacing: 10) {
						about
						place { Text(verbatim: $0.short).truncationMode(.middle) }
					}
				}
				.lineLimit(1)
			}
		}
		.writing(.small)
		.foregroundStyle(look.inkSoft)
	}

	@ViewBuilder private var about: some View {
		if item.status == .failed {
			Text(.unsavedStatus).foregroundStyle(look.dangerInk)
		} else if let reason {
			Text("\(Text(verbatim: reason.before))\(Text(verbatim: reason.found).foregroundStyle(look.ink))\(Text(verbatim: reason.after))")
		} else if let detail {
			FoundText(text: detail, marked: marked, isQuiet: true)
		}
	}

	@ViewBuilder private func place(@ViewBuilder _ name: (VaultProjection) -> some View) -> some View {
		if let vault, item.status != .failed {
			HStack(spacing: 6) {
				VaultSign(vault: vault, size: 14)
				name(vault).accessibilityLabel(Text(verbatim: vault.name))
			}
		}
	}

	private var detail: String? {
		switch item.detail {
		case .text(let text): text
		case .cardEnd(let end): String(localized: .itemCardEndsIn(end: end))
		case .secureNote: String(localized: .itemSecureNote)
		case nil: nil
		}
	}
}

/// The letters that somebody searched for are bright, so the others step back.
struct FoundText: View {
	let text: String
	let marked: String
	var isQuiet = false
	@Environment(\.look) private var look

	var body: some View { Text(shown) }

	private var shown: AttributedString {
		var shown = AttributedString(text)
		let words = marked.split(whereSeparator: \.isWhitespace)
		var isFound = false
		for word in words {
			var rest = shown.startIndex..<shown.endIndex
			while let hit = shown[rest].range(of: word, options: [.caseInsensitive, .diacriticInsensitive]) {
				shown[hit].foregroundColor = look.ink
				isFound = true
				rest = hit.upperBound..<shown.endIndex
			}
		}
		if isFound, !isQuiet {
			for run in shown.runs where run.foregroundColor == nil { shown[run.range].foregroundColor = look.inkSoft }
		}
		return shown
	}
}

/// Always the same two places: the @ is the user name, the key is the password.
struct QuickCopies: View {
	let item: ListedItem
	var vault: VaultProjection?
	@Environment(Copier.self) private var copier

	var body: some View {
		HStack(spacing: 0) {
			ForEach(steps, id: \.self) { step in QuickCopy(item: item, vault: vault, step: step, isNext: next == step) }
		}
		.padding(.trailing, -8)
	}

	private var next: ItemStep? { copier.next.flatMap { $0.itemId == item.itemId ? $0.step : nil } }

	private var steps: [ItemStep] {
		guard item.category == .login else { return Array(item.steps.prefix(1)) }
		// After the password the code takes its place, for the third step of signing in.
		return item.steps.filter { $0 == .username || $0 == (next == .code ? .code : .password) }
	}
}

private struct QuickCopy: View {
	let item: ListedItem
	let vault: VaultProjection?
	let step: ItemStep
	let isNext: Bool
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look

	var body: some View {
		Button { Task { await copier.copy(step, of: item) } } label: {
			HStack(spacing: 6) {
				CopySign(place: Copier.place(item.itemId, step.rawValue), sign: sign)
				if isCode { Text(.itemStepCodeShort).writing(.small.medium) }
			}
			.foregroundStyle(isNext ? (isCode ? look.ink : look.brand) : look.inkQuiet)
			.padding(.horizontal, isCode ? 12 : 0)
			.frame(minWidth: isNext ? 36 : 44, minHeight: isNext ? 36 : 44)
			.background { if isNext { Color.clear.surface(.capsule, look.key, look.shadowKey) } }
			.padding(.horizontal, isNext ? 4 : 0)
			.frame(minHeight: 44)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
		.accessibilityLabel(Text(.itemCopyStepOf(step: String(localized: .itemCopyStep(label: String(localized: step.label))), title: whose)))
	}

	/// Two Items with one name are told apart by their Vault, also for whoever listens.
	private var whose: String { [item.title, vault?.name].compactMap { $0 }.joined(separator: ", ") }

	private var isCode: Bool { step == .code && item.category == .login }

	private var sign: ImageResource {
		guard item.category == .login else { return .lucideCopy }
		return switch step {
		case .username: .lucideAtSign
		case .password: .lucideKeyRound
		default: .lucideCopy
		}
	}
}
