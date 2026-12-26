import SwiftUI

struct AutoFillView: View {
	@Bindable var model: AutoFillModel

	var body: some View {
		NavigationStack {
			page
				.toolbar {
					ToolbarItem(placement: .cancellationAction) {
						Button(action: model.cancel) { Image(.lucideX) }.accessibilityLabel(Text(.cancel)).disabled(model.isWorking)
					}
				}
		}
		.task(id: model.rounds) { await model.watch() }
		.task(id: model.openId) { await model.followVaults() }
		.bitteryLook()
	}

	@ViewBuilder private var page: some View {
		switch model.stage {
		case .loading: WaitingPage()
		case .nobody: MessagePage(sign: .lucideKeyRound, title: .windowSignInTitle, text: .autofillSignInText) {}
		case .stopped(let title): MessagePage(sign: .lucideTriangleAlert, title: title, text: .mobileErrorStorage) {}
		case .locked(let account): Locked(model: model, account: account).id(account.accountId)
		case .open: Offers(model: model)
		}
	}
}

/// Says who it is, and nothing about what they have.
private struct Locked: View {
	@Bindable var model: AutoFillModel
	let account: AccountStatus
	@State private var unlock: UnlockModel
	@Environment(\.look) private var look

	init(model: AutoFillModel, account: AccountStatus) {
		(self.model, self.account) = (model, account)
		_unlock = State(initialValue: UnlockModel(core: model.core, accountId: account.accountId) { _ in Task { await model.opened(account) } })
	}

	var body: some View {
		OutsidePage(serverHost: model.website) {
			UnlockForm(model: unlock, name: account.displayName, title: "\(account.displayName)", rest: rest)
			if unlock.couldUseBiometrics { quicker }
		}
		.task {
			await unlock.readBiometrics(of: model.accounts.map(\.accountId))
			if unlock.isWithBiometrics { await unlock.openWithBiometrics() }
		}
	}

	private var quicker: some View {
		Toggle(isOn: $model.wantsBiometrics) {
			VStack(alignment: .leading, spacing: 0) {
				Text(.autofillQuicker(way: Biometrics.name)).writing(.row.medium)
				Text(.autofillQuickerText).writing(.small).foregroundStyle(look.inkSoft)
			}
		}
		.tint(look.main)
		.padding(.top, 28)
	}

	private var rest: LocalizedStringResource {
		if model.asksAgain { return .extPasskeyAskVerify }
		if account.waitingReason == .reauthenticationRequired { return .autofillSignInText }
		return unlock.isWithBiometrics ? .unlockBiometricText(way: Biometrics.name) : .unlockLocked
	}
}

private struct Offers: View {
	@Bindable var model: AutoFillModel
	@Environment(\.look) private var look

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 12) {
				if let problem = model.problem { Problem(problem) }
				// iOS has checked this one. What a website calls itself is not here.
				if isPasskey, let website = model.website { Text(verbatim: website).writing(.lead).lineLimit(2) }
				if model.query.isEmpty, model.offers.isEmpty, let similar = model.similar { SimilarPage(similar: similar, shown: model.website ?? "") }
				if model.query.isEmpty, model.offers.isEmpty {
					VStack(alignment: .leading, spacing: 4) {
						Text(nothing).writing(.lead).accessibilityAddTraits(.isHeader)
						if canSearch { Text(.autofillNothingText).writing(.row).foregroundStyle(look.inkSoft) }
					}
					.padding(.vertical, 12)
				}
				if model.query.isEmpty { rows(model.offers, onChoose: choose) } else { rows(model.found) { model.foreign = $0 } }
			}
			.padding(16)
			.frame(maxWidth: .infinity, alignment: .leading)
		}
		.background { AppGround().ignoresSafeArea() }
		.modifier(Search(isOn: canSearch, query: $model.query))
		.task(id: model.query) { await model.search() }
		.navigationTitle(Text(title))
		.navigationBarTitleDisplayMode(.inline)
		.disabled(model.isWorking)
		// One sheet for both questions, because iOS shows none while another one goes.
		.question(isPresented: Binding { model.foreign != nil || model.readable != nil || model.joining != nil } set: { if !$0 { leave() } }) {
			if let joining = model.joining {
				JoinQuestion(joining: joining) { Task { await model.join(true) } }
			} else if model.readable != nil {
				Question(title: .windowHttpTitle, text: .windowHttpText, confirm: .windowForeignFill, cancel: .cancel, onConfirm: { Task { await model.chooseReadable() } }) {}
			} else if let offer = model.foreign {
				ForeignQuestion(offer: offer, shown: model.website, isPortOpen: model.isPortOpen, isReadable: model.isPageReadable) { Task { await model.chooseForeign() } }
			}
		}
	}

	/// To leave the second question is a no, and the page still gets its answer.
	private func leave() {
		(model.foreign, model.readable) = (nil, nil)
		Task { await model.join(false) }
	}

	private func rows(_ offers: [Offer], onChoose: @escaping (Offer) -> Void) -> some View {
		VStack(spacing: 0) {
			ForEach(Array(offers.enumerated()), id: \.element.id) { index, offer in
				Button { onChoose(offer) } label: { row(offer) }
					.buttonStyle(PressedStyle())
					.overlay(alignment: .top) { if index > 0 { RowLine() } }
			}
		}
		.surface(.box, look.paper, look.shadowPaper)
	}

	private func choose(_ offer: Offer) { Task { await model.pick(offer) } }

	private var isPasskey: Bool {
		switch model.asked {
		case .password, .code: false
		case .passkey, .newPasskey: true
		}
	}

	/// A passkey belongs to its website and to no other.
	private var canSearch: Bool { !isPasskey }

	private var title: LocalizedStringResource {
		switch model.asked {
		case .newPasskey: .extPasskeyAskCreate
		case .passkey: .extPasskeyAskUse
		case .password, .code: model.website.map { "\($0)" } ?? .items
		}
	}

	private var nothing: LocalizedStringResource {
		switch model.asked {
		case .newPasskey: .extPasskeyAskNoPlace
		case .passkey: .extPasskeyAskNone
		case .password, .code: .autofillNothing
		}
	}

	private func row(_ offer: Offer) -> some View {
		HStack(spacing: Sizes.spacingMid) {
			ItemTile(
				item: ListedItem(
					category: offer.category, favorite: false, itemId: offer.itemId ?? "", status: .authoritative, steps: [], title: offer.title, vaultId: "",
					website: nil))
			VStack(alignment: .leading, spacing: 0) {
				Text(offer.isNewLogin ? .extPasskeyAskNewLogin : "\(offer.title)").writing(.row.medium)
				Text(verbatim: [offer.userName, offer.vaultName].filter { !$0.isEmpty }.joined(separator: ", ")).writing(.small).lineLimit(3).foregroundStyle(look.inkSoft)
				if let savedFor = offer.savedFor { Text(verbatim: savedFor).writing(.small).foregroundStyle(look.inkQuiet) }
			}
			Spacer(minLength: 0)
			if offer.losesEncryption { Sign(.lucideTriangleAlert, size: 16).foregroundStyle(look.inkQuiet).accessibilityLabel(Text(.windowHttpTitle)) }
			if case .passkey = offer.kind { Text(.itemValuePasskey).writing(.small).foregroundStyle(look.inkQuiet) }
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 8)
		.frame(minHeight: Sizes.spacingRow)
		.contentShape(.rect)
		.accessibilityElement(children: .combine)
	}
}

private struct Search: ViewModifier {
	let isOn: Bool
	@Binding var query: String

	func body(content: Content) -> some View {
		if isOn { content.searchable(text: $query, placement: .inSight, prompt: Text(.autofillOther)) } else { content }
	}
}

/// It counts for everybody who sees the Login, so it says how many that are.
private struct JoinQuestion: View {
	let joining: Joining
	let onConfirm: () -> Void

	var body: some View {
		Question(
			title: .windowAddTitle, text: .windowAddText(title: joining.offer.title, host: hostOf(joining.address)), confirm: .windowAdd, cancel: .windowNo,
			onConfirm: onConfirm
		) {
			if joining.otherPeople > 0 {
				Text(joining.otherPeople == 1 ? .windowAddPerson(vault: joining.vaultName) : .windowAddPeople(count: "\(joining.otherPeople)", vault: joining.vaultName))
					.writing(.row)
			}
		}
	}
}

/// Both addresses, one below the other, with what is different in red. Who looks at them finds a fake.
private struct TwoHosts: View {
	let saved: String
	let shown: String?
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 8) {
			line(.windowSavedFor, Text(verbatim: saved))
			if let shown { line(.windowShownIs, marked(shown)) }
		}
	}

	private func line(_ label: LocalizedStringResource, _ text: Text) -> some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(label).writing(.small).foregroundStyle(look.inkQuiet)
			text.writing(.secret)
		}
		.accessibilityElement(children: .combine)
	}

	private func marked(_ shown: String) -> Text {
		let (before, other, after) = difference(of: shown, to: saved)
		return Text(verbatim: before) + Text(verbatim: other).foregroundStyle(look.dangerInk) + Text(verbatim: after)
	}
}

/// Bittery cannot know whether it is a fake. It fills in nothing here by itself.
private struct SimilarPage: View {
	let similar: SimilarLogin
	let shown: String
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 8) {
			HStack(spacing: 8) {
				if similar.isSuspicious { Sign(.lucideTriangleAlert, size: 18).foregroundStyle(look.dangerInk) }
				Text(similar.isSuspicious ? .windowFakeTitle : .windowOtherTitle).writing(.lead).accessibilityAddTraits(.isHeader)
			}
			TwoHosts(saved: hostOf(similar.login.address), shown: shown)
			if similar.isSuspicious { Text(.windowFakeText(title: similar.login.title)).writing(.row).foregroundStyle(look.inkSoft) }
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.box, look.paper, look.shadowPaper)
	}
}

private struct ForeignQuestion: View {
	let offer: Offer
	let shown: String?
	let isPortOpen: Bool
	let isReadable: Bool
	let onConfirm: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		let saved = offer.savedFor.flatMap { $0.isEmpty ? nil : $0 } ?? offer.title
		if isPortOpen, let shown, saved.split(separator: ":").first == shown[...] {
			// It is the right host, and nobody knows more.
			Question(
				title: .autofillSameHostTitle(title: offer.title), text: .autofillSameHostText(host: shown), confirm: .windowFill, cancel: .cancel,
				onConfirm: onConfirm
			) { hosts(saved, nil) }
		} else {
			Question(title: .windowForeignTitle, text: .windowForeignText, confirm: .windowForeignFill, cancel: .cancel, onConfirm: onConfirm) {
				hosts(saved, shown)
			}
		}
	}

	private func hosts(_ saved: String, _ shown: String?) -> some View {
		VStack(alignment: .leading, spacing: 12) {
			TwoHosts(saved: saved, shown: shown)
			if isReadable { Text(.windowHttpText).writing(.small).foregroundStyle(look.inkSoft) }
		}
		.padding(.top, 12)
	}
}
