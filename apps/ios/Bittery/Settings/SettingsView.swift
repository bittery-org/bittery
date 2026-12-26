import SwiftUI

/// The person, and what is set for this Device.
struct SettingsView: View {
	private enum Open: Identifiable {
		case person, password, kit, words, devices, travel, delete
		var id: Self { self }
	}

	let account: AccountStatus
	let vaults: [VaultProjection]
	let team: TeamModel
	let isTravelling: Bool
	let onSuggestions: () -> Void
	let onDeleted: () -> Void
	let onLogOut: () -> Void
	@State private var model: DeviceSettingsModel
	@State private var own: AccountModel
	@State private var open: Open?
	/// iOS shows no sheet while another one goes.
	@State private var next: Open?
	@Environment(\.look) private var look

	init(
		core: any CoreClient, account: AccountStatus, messages: Messages, vaults: [VaultProjection], team: TeamModel, isTravelling: Bool,
		showsDevices: Bool = false, onSuggestions: @escaping () -> Void, onDeleted: @escaping () -> Void, onLogOut: @escaping () -> Void
	) {
		(self.account, self.vaults, self.team, self.isTravelling) = (account, vaults, team, isTravelling)
		(self.onSuggestions, self.onDeleted, self.onLogOut) = (onSuggestions, onDeleted, onLogOut)
		_open = State(initialValue: showsDevices ? .devices : nil)
		_own = State(initialValue: AccountModel(core: core, accountId: account.accountId, messages: messages))
		_model = State(initialValue: DeviceSettingsModel(core: core, accountId: account.accountId, messages: messages))
	}

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				Button { open = .person } label: { Person(account: account) }.buttonStyle(PressedStyle())
				heading(.settingsAccess)
				VStack(spacing: 0) {
					line(.masterPassword, passwordState) { open = .password }
					divider
					line(.kit, kitState, isWrong: own.user?.hasRecoveryKey == false) { open = .kit }
					divider
					line(.ownWords, String(localized: .ownWordsSaid)) { open = .words }
					divider
					line(.devices, devicesState) { open = .devices }
				}
				.surface(.box, look.paper, look.shadowPaper)
				heading(.settingsThisDevice)
				ThisDevice(model: model, loadsIcons: !account.hidesWebsiteIcons, onSuggestions: onSuggestions).surface(.box, look.paper, look.shadowPaper)
				heading(.settingsData)
				line(.travel, String(localized: isTravelling ? .travelIsOn : .travelWhat)) { open = .travel }.surface(.box, look.paper, look.shadowPaper)
				line(.accountDelete, String(localized: .accountDeleteWhat), isDangerous: true) { open = .delete }.surface(.box, look.paper, look.shadowPaper)
					.padding(.top, 20)
				Button(action: onLogOut) {
					Label { Text(.navMenuLogOut) } icon: { Sign(.lucideLogOut, size: 16) }
				}
				.bitteryButton(.quietDanger)
				.padding(.top, 20)
				About().padding(.top, 8)
			}
			.padding(.horizontal, 16)
			.padding(.bottom, 24)
		}
		.navigationTitle(Text(.settings))
		.navigationBarTitleDisplayMode(.inline)
		.task { await model.read() }
		.task { await own.read() }
		.sheet(item: $open, onDismiss: { (open, next) = (next, nil) }) { sheet($0) }
	}

	@ViewBuilder private func sheet(_ open: Open) -> some View {
		let (owner, email) = (account.displayName, account.displayIdentity?.email ?? "")
		switch open {
		case .person: PersonSheet(model: own, owner: owner, email: email, isTravelling: isTravelling)
		case .password: PasswordSheet(model: own, owner: owner, isTravelling: isTravelling)
		case .kit: KitSheet(model: own, owner: owner, hint: account.displayIdentity?.secretKeyHint, isTravelling: isTravelling)
		case .words: WordsSheet(team: team)
		case .devices: DevicesSheet(model: own) { next = .password }
		case .travel: TravelSheet(model: own, vaults: vaults, isOn: isTravelling)
		case .delete: DeleteSheet(model: own, vaults: vaults, email: email, onDeleted: onDeleted)
		}
	}

	private var passwordState: String {
		guard let at = own.user?.passwordChangedAt else { return String(localized: .passwordNoNeed) }
		if isToday(at) { return String(localized: .passwordChangedToday) }
		return "\(String(localized: .passwordSince(month: monthOf(at)))) \(String(localized: .passwordNoNeed))"
	}

	private var kitState: String {
		guard let user = own.user else { return String(localized: .kitWayBack) }
		if !user.hasRecoveryKey { return String(localized: .kitIsMissing) }
		if let at = user.kitCheckedAt { return String(localized: isToday(at) ? .kitCheckedToday : .kitCheckedIn(month: monthOf(at))) }
		guard let at = user.recoveryKeyCreatedAt else { return String(localized: .kitWayBack) }
		return String(localized: isToday(at) ? .kitMadeToday : .kitMadeIn(month: monthOf(at)))
	}

	private var devicesState: String {
		guard let others = own.devices?.filter({ !$0.isCurrentSession }) else { return String(localized: .devicesWhat) }
		return String(localized: others.isEmpty ? .devicesOnlyThis : .devicesThisAnd(devices: othersInRow(others)))
	}

	private func heading(_ text: LocalizedStringResource) -> some View {
		Text(text).writing(.tiny.medium).foregroundStyle(look.inkQuiet).accessibilityAddTraits(.isHeader)
			.padding(.horizontal, Sizes.spacingInset).padding(.top, 28).padding(.bottom, 6)
	}

	private var divider: some View { look.line.frame(height: 1).padding(.horizontal, Sizes.spacingInset) }

	private func line(
		_ name: LocalizedStringResource, _ state: String, isWrong: Bool = false, isDangerous: Bool = false, _ action: @escaping () -> Void
	) -> some View {
		Button(action: action) {
			HStack(spacing: 8) {
				VStack(alignment: .leading, spacing: 0) {
					Text(name).writing(.row.medium).foregroundStyle(isDangerous ? look.dangerInk : look.ink)
					Text(verbatim: state).writing(.small).foregroundStyle(isWrong ? look.dangerInk : look.inkSoft).multilineTextAlignment(.leading)
				}
				Spacer(minLength: 0)
				Sign(.lucideChevronRight, size: 14).foregroundStyle(look.inkQuiet)
			}
			.padding(.horizontal, Sizes.spacingInset)
			.padding(.vertical, 10)
			.frame(minHeight: 56)
			.contentShape(.rect)
		}
		.buttonStyle(PressedStyle())
	}
}

private struct Person: View {
	let account: AccountStatus
	@Environment(\.look) private var look

	var body: some View {
		HStack(alignment: .top, spacing: 16) {
			Avatar(name: account.displayName, size: 64, writing: .big)
			VStack(alignment: .leading, spacing: 0) {
				Text(verbatim: account.displayName).writing(.title).foregroundStyle(look.ink).accessibilityAddTraits(.isHeader)
				if let identity = account.displayIdentity {
					Text(verbatim: identity.email).writing(.small)
					HStack(spacing: 6) {
						Sign(.lucideGlobe, size: 14)
						Text(verbatim: hostOf(identity.serverUrl)).writing(.small)
					}
				}
			}
			.foregroundStyle(look.inkQuiet)
			Spacer(minLength: 0)
			Text(.settingEdit).writing(.small.medium).foregroundStyle(look.inkSoft)
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 16)
		.contentShape(.rect)
		.accessibilityElement(children: .combine)
	}
}

/// Bittery is free software, and whoever uses it can find out how it works.
private struct About: View {
	private static let source = "https://github.com/bittery-org/bittery"
	@Environment(\.look) private var look

	var body: some View {
		VStack(alignment: .leading, spacing: 4) {
			Text(verbatim: "Bittery \(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "")")
			Text(.aboutLicense)
			if let source = URL(string: Self.source), let report = URL(string: "\(Self.source)/issues") {
				Link(destination: source) { Text(.aboutSource).underline() }.frame(minHeight: 44)
				Link(destination: report) { Text(.aboutReport).underline() }.frame(minHeight: 44)
			}
		}
		.writing(.small)
		.foregroundStyle(look.inkQuiet)
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 16)
	}
}
