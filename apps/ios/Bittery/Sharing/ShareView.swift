import SwiftUI

/// Hands an Item to somebody without Bittery, with a link. The link stands here once.
struct ShareView: View {
	@State private var model: ShareModel
	@State private var isLeaving = false
	private let core: any CoreClient
	private let account: AccountStatus
	private let messages: Messages
	/// Whoever has Bittery gets the Item in a Vault. Nothing if there is none for it.
	private let onTeam: (() -> Void)?
	private let onAllLinks: () -> Void
	@Environment(\.dismiss) private var dismiss
	@Environment(\.look) private var look

	init(
		core: any CoreClient, item: ItemProjection, account: AccountStatus, messages: Messages, onTeam: (() -> Void)?,
		onAllLinks: @escaping () -> Void
	) {
		_model = State(initialValue: ShareModel(core: core, item: item))
		(self.core, self.account, self.messages) = (core, account, messages)
		(self.onTeam, self.onAllLinks) = (onTeam, onAllLinks)
	}

	var body: some View {
		NavigationStack {
			ScrollView {
				Group {
					if model.links.isEmpty {
						ShareForm(
							core: core, model: model, isOffline: account.offline != nil, messages: messages, onTeam: onTeam, onAllLinks: onAllLinks)
					} else {
						NewLinks(model: model)
					}
				}
				.padding(.horizontal, 16)
				.padding(.vertical, 12)
			}
			.solidEdges()
			.scrollDismissesKeyboard(.interactively)
			.background { look.sheet.ignoresSafeArea() }
			.navigationTitle(Text(.itemShareWithLink))
			.navigationBarTitleDisplayMode(.inline)
			// Whoever has a link reads the Item with it, so it does not shine through.
			.toolbarBackground(look.sheet, for: .navigationBar)
			.toolbarBackgroundVisibility(.visible, for: .navigationBar)
			.toolbar {
				ToolbarItem(placement: .cancellationAction) {
					Button { if model.uncopied.isEmpty { dismiss() } else { isLeaving = true } } label: { Image(.lucideX) }
						.accessibilityLabel(Text(.uiClose))
						.disabled(model.isCreating)
				}
			}
		}
		.presentationDetents([.large])
		.presentationBackground { look.sheet }
		.interactiveDismissDisabled(!model.uncopied.isEmpty || model.isCreating)
		.confirmationDialog(
			Text(isForMany ? .shareLeaveManyTitle : .shareLeaveTitle), isPresented: $isLeaving, titleVisibility: .visible
		) {
			Button(role: .destructive) { dismiss() } label: { Text(.shareLeave) }
			Button(role: .cancel) {} label: { Text(isForMany ? .shareStayMany : .shareStay) }
		} message: {
			isForMany
				? Text(.shareLeaveManyText(people: peopleWord(model.uncopied.compactMap(\.email)))) : Text(.shareLeaveText)
		}
		.showingMessages()
		.task { await model.readOpenLinks() }
		.task { if let url = account.displayIdentity?.serverUrl { await model.askAboutMail(url) } }
		.bitteryLook()
	}

	private var isForMany: Bool { model.links.count > 1 }
}

private struct ShareForm: View {
	let core: any CoreClient
	@Bindable var model: ShareModel
	let isOffline: Bool
	let messages: Messages
	let onTeam: (() -> Void)?
	let onAllLinks: () -> Void
	@State private var revoked: LinkToRevoke?
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 18) {
			// The links say what was chosen when the first one was made.
			VStack(alignment: .leading, spacing: 18) { questions }.disabled(model.isCreating)
			if model.hasCode { Text(.shareCodeWarning).writing(.small).foregroundStyle(look.symbol) }
			if isOffline { Text(.shareOffline).writing(.row).foregroundStyle(look.inkSoft) }
			if let problem = model.problem { Problem(problem) }
			let count = model.isForPeople ? model.addresses.count : 1
			Button { Task { await model.create() } } label: { Text(count > 1 ? .shareCreateMany(count: "\(count)") : .shareCreate) }
				.bitteryButton(.main, .wide, busy: model.isCreating ? .shareCreating : nil)
				.disabled(isOffline)
			if let onTeam {
				Button(action: onTeam) { Label { Text(.shareWithTeam) } icon: { Sign(.lucideUsers, size: 16) } }.bitteryButton(.quiet, .wide)
					.disabled(model.isCreating)
			}
		}
		.revoking($revoked, core: core, messages: messages) { _ in Task { await model.readOpenLinks() } }
	}

	@ViewBuilder private var questions: some View {
		Text(.shareIntro).writing(.row).foregroundStyle(look.inkSoft)
		openLinks
		part(.shareWho, hint: model.sendsMail ? nil : .shareNoMail) {
			if model.sendsMail {
				Segmented(label: .shareWho, value: model.isForPeople, options: [(false, .shareAnyone), (true, .shareCertainPeople)]) {
					model.isForPeople = $0
				}
			} else {
				Text(.shareAnyone).writing(.row)
			}
		}
		if model.isForPeople { People(model: model) }
		part(.shareValid, hint: .shareEnds(moment: momentWord(.now.addingTimeInterval(model.validity.seconds)))) {
			Segmented(label: .shareValid, value: model.validity, options: ShareExpiration.choices.map { ($0, $0.label) }) { model.validity = $0 }
		}
		VStack(spacing: 0) {
			choice(.shareOnce, model.isOnce ? .shareOnceHint : nil, $model.isOnce)
			choice(.shareName, model.isNamed ? .shareNameOn : .shareNameOff, $model.isNamed)
			if model.item.hasTotp, model.item.data.category != .authenticator {
				choice(.shareCode, model.hasCode ? .shareCodeOn : .shareCodeOff, $model.hasCode)
			}
		}
	}

	/// Whoever makes another link should know about the ones that are open.
	@ViewBuilder private var openLinks: some View {
		if let link = model.open.first {
			HStack(spacing: 12) {
				Group {
					if model.open.count == 1 {
						Text(.shareLinkOpen(who: String(localized: link.whoMay), validity: String(localized: link.validity()), opened: String(localized: link.opened)))
					} else {
						Text(.shareLinksOpen(count: "\(model.open.count)", people: peopleWord(model.open.map(\.whoItIsFor).uniqued())))
					}
				}
				.writing(.small).foregroundStyle(look.inkSoft)
				Spacer(minLength: 0)
				if model.open.count == 1 {
					Button {
						revoked = LinkToRevoke(accountId: model.item.accountId, itemId: model.item.itemId, title: model.item.data.title, linkId: link.id)
					} label: { Text(.shareRevoke) }
					.bitteryButton(.quiet)
				} else {
					Button(action: onAllLinks) { Text(.shareLinksShow) }.bitteryButton(.quiet)
				}
			}
			.padding(.leading, 16)
			.padding(.vertical, 6)
			.surface(.inner, look.well, look.shadowWell)
		}
	}

	private func part(
		_ label: LocalizedStringResource, hint: LocalizedStringResource?, @ViewBuilder content: () -> some View
	) -> some View {
		VStack(alignment: .leading, spacing: 6) {
			Text(label).writing(.small).foregroundStyle(look.inkQuiet)
			content()
			if let hint { Text(hint).writing(.small).foregroundStyle(look.inkQuiet) }
		}
	}

	private func choice(_ label: LocalizedStringResource, _ note: LocalizedStringResource?, _ isOn: Binding<Bool>) -> some View {
		Toggle(isOn: isOn) {
			VStack(alignment: .leading, spacing: 0) {
				Text(label).writing(.row)
				if let note { Text(note).writing(.small).foregroundStyle(look.inkQuiet) }
			}
		}
		.tint(look.main)
		.frame(minHeight: 56)
	}
}

/// The people who may open a link. Each of them gets one of their own.
private struct People: View {
	@Bindable var model: ShareModel
	@FocusState private var isWriting: Bool
	@Environment(\.look) private var look

	var body: some View {
		EntryLine(
			label: .itemValueEmail, hint: model.addresses.count > 1 ? .sharePeopleHint : .shareOnePersonHint, error: model.addressProblem
		) {
			VStack(alignment: .leading, spacing: 6) {
				ForEach(model.addresses, id: \.self) { address in
					Button { model.remove(address) } label: {
						HStack(spacing: 8) {
							Text(verbatim: address).writing(.row)
							Sign(.lucideX, size: 14).foregroundStyle(look.inkQuiet)
						}
						.touchable(36)
					}
					.buttonStyle(PressedStyle())
					.accessibilityLabel(Text(.formRemove(name: address)))
				}
				TextField(text: $model.written, axis: .horizontal) { Text(.itemValueEmail) }
					.accessibilityLabel(Text(.itemValueEmail))
					.writing(.row)
					.keyboardType(.emailAddress)
					.textInputAutocapitalization(.never)
					.submitLabel(.done)
					.focused($isWriting)
					.frame(minHeight: 28)
					.onSubmit {
						// The next one follows, until nobody has written anything.
						let isLast = model.written.isEmpty
						model.take()
						isWriting = !isLast
					}
			}
		}
		.onAppear { isWriting = true }
	}
}

/// What nobody has copied is gone with the page.
private struct NewLinks: View {
	let model: ShareModel
	@State private var sent: CreatedLink?
	@Environment(Copier.self) private var copier
	@Environment(\.isSceneCaptured) private var isCaptured
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 16) {
			Text(isForMany ? .shareLinksOnlyNow : .shareLinkOnlyNow).writing(.row).foregroundStyle(look.inkSoft)
			ForEach(model.links) { link in line(link) }
			if isForMany, !made.isEmpty {
				Button { copy(made) } label: { Text(.shareCopyAll) }.bitteryButton(.normal, .wide)
			}
			Text(verbatim: says).writing(.row).foregroundStyle(look.inkSoft)
		}
		.sheet(item: $sent) { link in
			if let url = link.url.flatMap(URL.init(string:)) {
				SendSheet(url: url) { model.noteCopied([link.id]) }.presentationDetents([.medium, .large]).ignoresSafeArea()
			}
		}
	}

	private var isForMany: Bool { model.links.count > 1 }
	private var made: [CreatedLink] { model.links.filter { $0.url != nil } }

	private func line(_ link: CreatedLink) -> some View {
		VStack(alignment: .leading, spacing: 8) {
			if let email = link.email { Text(verbatim: email).writing(.row.medium) }
			if let url = link.url {
				if isCaptured { HiddenSecret() } else { Text(verbatim: url).writing(.secret).privacySensitive().lineLimit(isForMany ? 1 : nil) }
				HStack(spacing: 8) {
					Button { copy([link]) } label: { Text(link.isCopied ? .shareIsCopied : .shareCopy) }
						.bitteryButton(link.isCopied || isForMany ? .normal : .main)
						.accessibilityLabel(Text(link.email.map { .shareCopyFor(email: $0) } ?? .shareCopy))
					Button { sent = link } label: { Label { Text(.itemShare) } icon: { Sign(.lucideShare, size: 16) } }.bitteryButton()
						.accessibilityLabel(Text(.itemShare) + Text(verbatim: link.email.map { ", \($0)" } ?? ""))
				}
			} else if let problem = link.problem {
				Problem(problem)
				Button { Task { await model.retry(link) } } label: { Text(.shareAgain) }.bitteryButton()
			} else {
				Spinner()
			}
		}
		.padding(16)
		.frame(maxWidth: .infinity, alignment: .leading)
		.surface(.inner, look.well, look.shadowWell)
	}

	private func copy(_ links: [CreatedLink]) {
		let isOne = links.count == 1
		copier.copySecret(
			isOne ? links[0].url ?? "" : links.map { "\($0.email ?? "") \($0.url ?? "")" }.joined(separator: "\n"),
			of: model.item.itemId, named: isOne ? "link:\(links[0].id)" : "links")
		model.noteCopied(links.map(\.id))
	}

	private var says: String {
		let end = momentWord(model.links.compactMap(\.endsAt).first ?? .now)
		let who: LocalizedStringResource =
			isForMany ? .shareSaysPeople : model.links.first?.email.map { .shareSaysPerson(email: $0) } ?? .shareSaysAnyone
		let once: [LocalizedStringResource] =
			model.terms?.isOnce == true
			? (isForMany ? [.shareSaysOnceEach, .shareSaysOnceEndMany(moment: end)] : [.shareSaysOnce, .shareSaysOnceEnd(moment: end)])
			: [isForMany ? .shareSaysEndMany(moment: end) : .shareSaysEnd(moment: end)]
		return ([who] + once).map { String(localized: $0) }.joined(separator: " ")
	}
}

extension ShareExpiration {
	fileprivate var label: LocalizedStringResource {
		switch self {
		case ._1hour: .shareForHour
		case ._1day: .shareForDay
		case ._7days, ._14days: .shareForWeek
		case ._30days: .shareForMonth
		}
	}
}
