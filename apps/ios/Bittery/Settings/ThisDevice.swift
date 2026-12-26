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
