import SwiftUI

/// The person, and what is set for this Device.
struct SettingsView: View {
	let account: AccountStatus
	let onLogOut: () -> Void
	@State private var model: DeviceSettingsModel
	@Environment(\.look) private var look

	init(core: any CoreClient, account: AccountStatus, messages: Messages, onLogOut: @escaping () -> Void) {
		(self.account, self.onLogOut) = (account, onLogOut)
		_model = State(initialValue: DeviceSettingsModel(core: core, accountId: account.accountId, messages: messages))
	}

	var body: some View {
		ScrollView {
			VStack(alignment: .leading, spacing: 0) {
				Person(account: account)
				Text(.settingsThisDevice).writing(.tiny.medium).foregroundStyle(look.inkQuiet)
					.accessibilityAddTraits(.isHeader)
					.padding(.horizontal, Sizes.spacingInset)
					.padding(.top, 28)
					.padding(.bottom, 6)
				ThisDevice(model: model).surface(.box, look.paper, look.shadowPaper)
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
						Text(verbatim: serverOnKit(identity.serverUrl)).writing(.small)
					}
				}
			}
			.foregroundStyle(look.inkQuiet)
		}
		.padding(.horizontal, Sizes.spacingInset)
		.padding(.vertical, 16)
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
