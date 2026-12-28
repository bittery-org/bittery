import SwiftUI

/// Light, dark or whatever the system has.
enum Colors: String, CaseIterable {
	case light, dark, system

	static let key = "colors"

	var label: LocalizedStringResource {
		switch self {
		case .light: .colorsLight
		case .dark: .colorsDark
		case .system: .colorsSystem
		}
	}

	var scheme: ColorScheme? {
		switch self {
		case .light: .light
		case .dark: .dark
		case .system: nil
		}
	}
}

/// What has so few possibilities that all of them stand in its line. It counts at once.
struct ThisDevice: View {
	let model: DeviceSettingsModel
	let loadsIcons: Bool
	/// iOS may now know the websites, or no longer.
	let onSuggestions: () -> Void
	@AppStorage(Colors.key) private var colors = Colors.system
	@Environment(\.look) private var look
	@Environment(\.openURL) private var openURL

	var body: some View {
		VStack(spacing: 0) {
			SettingLine(name: .colors) {
				Segmented(label: .colors, value: colors, options: Colors.allCases.map { ($0, $0.label) }) { colors = $0 }
			}
			divider
			Button {
				if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
			} label: {
				HStack {
					Text(.language).writing(.row.medium)
					Spacer()
					Text(verbatim: language).writing(.small).foregroundStyle(look.inkQuiet)
					Sign(.lucideChevronRight, size: 14).foregroundStyle(look.inkQuiet)
				}
				.padding(.horizontal, Sizes.spacingInset)
				.frame(minHeight: 52)
				.contentShape(.rect)
			}
			.buttonStyle(PressedStyle())
			divider
			SettingLine(name: .lockByItself) {
				// Too long to stand beside the times.
				Segmented(label: .lockByItself, value: model.lockAfter, options: [(DeviceSettingsModel.onLeaving, .mobileLockOnLeaving)]) { choice in
					Task { await model.lock(after: choice) }
				}
				Segmented(label: .lockAfter, value: model.lockAfter, options: model.lockTimes.map { ($0, word($0)) }) { time in
					Task { await model.lock(after: time) }
				}
			}
			if model.hasBiometrics { biometrics }
			divider
			Toggle(isOn: Binding { loadsIcons } set: { isOn in Task { await model.loadIcons(isOn) } }) {
				Text(.websiteIcons).writing(.row.medium)
			}
			.tint(look.main)
			.padding(.horizontal, Sizes.spacingInset)
			.frame(minHeight: 52)
			divider
			AutoFillSetting(onChange: onSuggestions)
			if let routes = model.routes {
				divider
				ServerRoutes(model: model, routes: routes)
			}
		}
	}

	@ViewBuilder private var biometrics: some View {
		let way = Biometrics.name
		divider
		if model.isEnrolled {
			Toggle(isOn: Binding { model.usesBiometrics } set: { isOn in Task { await model.useBiometrics(isOn) } }) {
				Text(.biometricUnlock(way: way)).writing(.row.medium)
			}
			.tint(look.main)
			.padding(.horizontal, Sizes.spacingInset)
			.frame(minHeight: 52)
		} else {
			SettingLine(name: .biometricUnlock(way: way)) {
				Text(.mobileBiometricNotSetUp(way: way)).writing(.small).foregroundStyle(look.inkQuiet)
			}
		}
		if model.usesBiometrics {
			divider
			SettingLine(name: .reentryAfter) {
				Segmented(
					label: .reentryAfter, value: model.reentryAfter,
					options: DeviceSettingsModel.periods.map { ($0, .reentryDays(count: "\(DeviceSettingsModel.days($0))")) }
				) { period in Task { await model.askAgain(after: period) } }
			}
		}
	}

	private var divider: some View { look.line.frame(height: 1).padding(.horizontal, Sizes.spacingInset) }

	private var language: String {
		let code = Bundle.main.preferredLocalizations.first ?? "en"
		return Locale(identifier: code).localizedString(forLanguageCode: code)?.capitalized ?? code
	}

	private func word(_ time: Int) -> LocalizedStringResource {
		if time == DeviceSettingsModel.never { return .lockNever }
		let minutes = DeviceSettingsModel.minutes(time)
		return minutes < 60 ? .lockMinutes(count: "\(minutes)") : .lockHours(count: "\(minutes / 60)")
	}
}

struct SettingLine<Content: View>: View {
	let name: LocalizedStringResource
	@ViewBuilder let content: () -> Content

	var body: some View {
		VStack(alignment: .leading, spacing: 8) {
			Text(name).writing(.row.medium)
			content()
		}
		.frame(maxWidth: .infinity, alignment: .leading)
		.padding(.init(top: 12, leading: Sizes.spacingInset, bottom: 14, trailing: Sizes.spacingInset))
	}
}

private struct ServerRoutes: View {
	let model: DeviceSettingsModel
	let routes: [String]
	@State private var address = ""
	@State private var scanning = false
	@Environment(\.look) private var look

	var body: some View {
		SettingLine(name: .privateRoutes) {
			Text(.privateRoutesText).writing(.small).foregroundStyle(look.inkSoft)
			ForEach(routes, id: \.self) { route in
				HStack {
					Text(verbatim: route).writing(.small)
					Spacer()
					Button { Task { _ = await model.changeRoute(route, remove: true) } } label: { Text(.privateRouteRemove) }
						.bitteryButton(.quiet)
				}
			}
			if routes.count >= 4 {
				Text(.privateRouteLimit).writing(.small).foregroundStyle(look.inkSoft)
			} else {
				Field(label: .serverStepAddress, text: $address, placeholder: .privateRouteExample, isSecret: address.contains("#"))
					.keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
				HStack {
					Button { scanning = true } label: { Text(.kitScan) }.bitteryButton(.quiet)
					Spacer()
					Button {
						Task { if await model.changeRoute(address, remove: false) { address = "" } }
					} label: { Text(.privateRouteCheck) }
					.bitteryButton(.normal, busy: model.isWorking ? .serverStepBusy : nil)
					.disabled(address.isEmpty)
				}
			}
		}
		.disabled(model.isWorking)
		.question(isPresented: $scanning) {
			CodeScanner(readsAddress: true) { code in
				guard let candidate = await model.route(from: code) else { return false }
				address = candidate
				scanning = false
				return true
			}
		}
	}
}
