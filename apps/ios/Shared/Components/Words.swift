import Foundation

/// "vor 12 Minuten"
func ago(_ text: String, now: Date = .now) -> String {
	let seconds = Int(now.timeIntervalSince(moment(text) ?? now))
	guard let (unit, length) = [(Calendar.Component.day, 86_400), (.hour, 3_600), (.minute, 60)].first(where: { seconds >= $0.1 }) else {
		return String(localized: .timeJustNow)
	}
	let words = RelativeDateTimeFormatter()
	words.unitsStyle = .full
	var time = DateComponents()
	time.setValue(-(seconds / length), for: unit)
	return words.localizedString(from: time)
}

/// The name somebody gave it. Until then the Server calls it "Firefox on Windows", in English only.
func nameOfDevice(_ name: String?, browser: String?, system: String?) -> String {
	if let browser, let system, name == "\(browser) on \(system)" { return String(localized: .deviceSoftware(browser: browser, system: system)) }
	if let (_, app, system) = name?.wholeMatch(of: /(Bittery(?: Desktop)?) on (.+)/)?.output {
		return String(localized: .deviceSoftware(browser: String(app), system: String(system)))
	}
	return name.flatMap { $0.isEmpty ? nil : $0 } ?? String(localized: .deviceUnnamed)
}

/// Enough to notice a slip. The Server decides.
func isEmail(_ text: String) -> Bool { text.wholeMatch(of: /[^\s@]+@[^\s@]+\.[^\s@.]+/) != nil }

extension WordLanguage {
	/// The one that the texts of the app are in.
	static var ofApp: WordLanguage { Bundle.main.preferredLocalizations.first?.hasPrefix("de") == true ? .de : .en }
}
