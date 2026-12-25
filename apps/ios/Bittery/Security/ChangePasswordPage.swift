import SwiftUI

/// From a bad password to a good one: sign in there, set the new one there, save it here.
@MainActor @Observable
final class ChangePasswordModel {
	private static let strong = PasswordRecipe.characters(digits: true, length: 16, symbols: true)
	/// For a website that does not take the strong one.
	private static let plain = PasswordRecipe.characters(digits: true, length: 12, symbols: false)

	private(set) var made: String?
	private(set) var isSaving = false
	private var isPlain = false
	let item: ItemProjection
	private let core: any CoreClient
	private let security: SecurityModel
	private let messages: Messages

	init(core: any CoreClient, item: ItemProjection, security: SecurityModel, messages: Messages) {
		(self.core, self.item, self.security, self.messages) = (core, item, security, messages)
	}

	private var old: String { item.data.value(of: .password) ?? "" }
	private var taken: String? { security.taken(for: item.itemId, now: old) }
	var password: String? { taken ?? made }

	/// 1: sign in there. 2: set the new one there. 3: save it here.
	var step: Int { taken != nil ? 3 : made != nil ? 2 : 1 }

	func begin() async { await make(Self.strong) }

	func makeOther() async {
		isPlain.toggle()
		await make(isPlain ? Self.plain : Self.strong)
		if password != nil { messages.say(isPlain ? .changeOtherMadePlain(count: "12") : .changeOtherMade(count: "16")) }
	}

	func takeAlong() { if let password { security.take(password, along: item.itemId, insteadOf: old) } }

	/// Answers whether it is in the Item now.
	func save() async -> Bool {
		guard let password, !isSaving else { return false }
		isSaving = true
		defer { isSaving = false }
		let (others, isAlsoWeak) = (security.others(like: item.itemId), security.group(of: item.itemId)?.isAlsoWeak == true)
		let request = RuntimeRequest.setLoginPassword(accountId: item.accountId, itemId: item.itemId, password: password)
		switch await core.request(request) {
		case .succeeded(.accepted):
			security.forget(item.itemId)
			messages.say(said(others, isAlsoWeak: isAlsoWeak))
			return true
		case .succeeded(.itemEditNotSaved): messages.problem(.unsavedStatus)
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		case .failed(let error): messages.problem(error.code.text)
		}
		return false
	}

	private func said(_ others: [ListedItem], isAlsoWeak: Bool) -> LocalizedStringResource {
		guard let other = others.first else { return .changeSaved }
		if others.count > 1 { return .changeSavedOthers(count: "\(others.count)") }
		return isAlsoWeak ? .changeSavedOther(title: other.title) : .changeSavedBoth(title: other.title)
	}

	private func make(_ recipe: PasswordRecipe) async {
		switch await core.request(.makePassword(recipe: recipe)) {
		case .succeeded(.passwordMade(let new)):
			security.forget(item.itemId)
			made = new.password
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		case .failed(let error): messages.problem(error.code.text)
		}
	}
}

struct ChangePasswordPage: View {
	let core: any CoreClient
	let security: SecurityModel
	let vaults: [VaultProjection]
	let messages: Messages
	let onDone: () -> Void
	@State private var open: OpenItemModel
	@Environment(\.look) private var look

	init(
		core: any CoreClient, accountId: String, itemId: String, security: SecurityModel, vaults: [VaultProjection], messages: Messages,
		onDone: @escaping () -> Void
	) {
		(self.core, self.security, self.vaults, self.messages, self.onDone) = (core, security, vaults, messages, onDone)
		_open = State(initialValue: OpenItemModel(core: core, accountId: accountId, itemId: itemId, messages: messages))
	}

	var body: some View {
		ScrollView {
			if let item = open.item {
				Change(core: core, item: item, security: security, vault: vaults.first { $0.vaultId == item.listed.vaultId }, messages: messages, onDone: onDone)
					// Another password from elsewhere begins this anew.
					.id(item.content.data.value(of: .password))
					.padding(.horizontal, 20)
					.padding(.vertical, 12)
			}
		}
		.solidEdges()
		.background { look.sheet.ignoresSafeArea() }
		.toolbarBackground(look.sheet, for: .navigationBar)
		.toolbarBackgroundVisibility(.visible, for: .navigationBar)
		.navigationTitle(Text(.changeNewPassword))
		.navigationBarTitleDisplayMode(.inline)
		.task { await open.watch() }
		.onChange(of: open.isGone) { _, isGone in if isGone { onDone() } }
	}
}

private struct Change: View {
	let item: OpenedItem
	let security: SecurityModel
	let vault: VaultProjection?
	let onDone: () -> Void
	@State private var model: ChangePasswordModel
	@Environment(Copier.self) private var copier
	@Environment(\.look) private var look
	@Environment(\.openURL) private var openURL
	@Environment(\.isSceneCaptured) private var isCaptured

	init(
		core: any CoreClient, item: OpenedItem, security: SecurityModel, vault: VaultProjection?, messages: Messages,
		onDone: @escaping () -> Void
	) {
		(self.item, self.security, self.vault, self.onDone) = (item, security, vault, onDone)
		_model = State(initialValue: ChangePasswordModel(core: core, item: item.content, security: security, messages: messages))
	}

	var body: some View {
		VStack(alignment: .leading, spacing: 16) {
			HStack(spacing: 14) {
				ItemTile(item: item.listed, size: 48)
				VStack(alignment: .leading, spacing: 0) {
					Text(verbatim: item.listed.title).writing(.title).accessibilityAddTraits(.isHeader)
					if let vault { Text(verbatim: vault.name).writing(.small).foregroundStyle(look.inkQuiet) }
				}
			}
			Text(verbatim: why).writing(.row).foregroundStyle(look.inkSoft)
			if vault?.canWrite == true {
				oldAccess
				steps
			} else {
				Text(host.map { .changeNotYoursAsk(person: $0) } ?? .changeNotYours).writing(.row)
			}
		}
		.frame(maxWidth: .infinity, alignment: .leading)
	}

	/// The worst alone is reason enough.
	private var why: String {
		let group = security.group(of: item.listed.itemId)
		if group?.problem == .leaked { return String(localized: .changeWhyLeaked) }
		if group == nil, let former = security.whoSaw(item.listed.itemId) { return String(localized: .changeWhySeen(name: firstName(former.name))) }
		let (others, isWeak) = (security.others(like: item.listed.itemId), group?.problem == .weak || group?.isAlsoWeak == true)
		var words: [LocalizedStringResource] = isWeak ? [.changeWhyWeak] : []
		if !others.isEmpty { words.append(.changeWhyReused(titles: peopleWord(others.map(\.title), shown: 3))) }
		if !isWeak, !others.isEmpty { words.append(others.count == 1 ? .changeWhyOne : .changeWhyMany) }
		return words.map { String(localized: $0) }.joined(separator: " ")
	}

	/// Whoever looks after the Vault, besides the person who asks.
	private var host: String? {
		let others = (vault?.members ?? []).filter { !$0.isYou }
		return (others.first { $0.role == .owner } ?? others.first { $0.role == .admin })?.name
	}

	/// What the website asks for before it lets somebody set a new password.
	private var oldAccess: some View {
		VStack(alignment: .leading, spacing: 6) {
			Text(.changeToSignIn).writing(.small).foregroundStyle(look.inkQuiet)
			ForEach(item.listed.steps.filter { $0 != .address }, id: \.self) { step in
				Button { Task { await copier.copy(step, of: item.listed) } } label: {
					HStack(spacing: 8) {
						CopySign(place: Copier.place(item.listed.itemId, step.rawValue), size: 16)
						if step == .password { Text(.changeOldPassword) }
						else if !step.isSecret, let value = item.content.data.value(of: step) { Text(verbatim: value).lineLimit(1) }
						else { Text(step.label) }
					}
				}
				.bitteryButton()
				.accessibilityLabel(Text(.itemCopyStep(label: String(localized: step.label))))
			}
		}
	}

	private var steps: some View {
		VStack(alignment: .leading, spacing: 8) {
			line(1, item.listed.website.map { .changeSignInAt(website: $0) } ?? .changeSignInThere, isOpen: model.step == 1) {
				Button {
					Task { await model.begin() }
					if let website = item.listed.website, let url = URL(string: "https://\(website)") { openURL(url) }
				} label: { Text(item.listed.website == nil ? .changeGoOn : .changeOpenWebsite) }
				.bitteryButton(.main, .wide)
			}
			line(2, .changeSetThere, isOpen: model.step > 1) {
				if let password = model.password {
					if isCaptured { HiddenSecret() } else { ShownSecret(text: password, writing: .lead.with { ($0.isMono, $0.weight) = (true, 450) }) }
					Button {
						copier.copySecret(password, of: item.listed.itemId, named: "new-password")
						model.takeAlong()
					} label: {
						HStack(spacing: 6) {
							CopySign(place: Copier.place(item.listed.itemId, "new-password"), size: 16)
							Text(.changeCopyNew)
						}
					}
					.bitteryButton(model.step == 2 ? .main : .normal, .wide)
				}
			}
			line(3, model.step < 3 ? .changeThenSave : item.listed.website == nil ? .changeWorked : .changeAcceptedThere, isOpen: model.step == 3) {
				Button { Task { if await model.save() { onDone() } } } label: { Text(.changeSaveHere) }
					.bitteryButton(.main, .wide, busy: model.isSaving ? .formSaving : nil)
				Button { Task { await model.makeOther() } } label: { Text(.changeOther) }.bitteryButton(.quiet, .wide)
			}
		}
	}

	private func line(
		_ number: Int, _ text: LocalizedStringResource, isOpen: Bool, @ViewBuilder actions: () -> some View
	) -> some View {
		let (isNow, isPast) = (number == model.step, number < model.step)
		return HStack(alignment: .top, spacing: 12) {
			ZStack {
				if isNow { Circle().fill(look.ink) } else { Circle().strokeBorder(look.lineStrong) }
				if isPast { Sign(.lucideCheck, size: 13).foregroundStyle(look.good) }
				else { Text(verbatim: "\(number)").writing(.tiny.strong, upTo: .xLarge).foregroundStyle(isNow ? look.sheet : look.inkQuiet) }
			}
			.frame(width: 24, height: 24)
			VStack(alignment: .leading, spacing: 10) {
				Text(text).writing(isNow ? .row.medium : .row).foregroundStyle(isNow ? look.ink : isPast ? look.inkSoft : look.inkQuiet)
				if isOpen { actions() }
			}
			.frame(maxWidth: .infinity, alignment: .leading)
		}
		.padding(16)
		.background { if isNow { Color.clear.surface(.inner, look.well, look.shadowWell) } }
		.accessibilityElement(children: .contain)
	}
}

func firstName(_ name: String) -> String { name.split(separator: " ").first.map(String.init) ?? name }
