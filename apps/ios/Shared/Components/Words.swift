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

/// Core writes moments with and without parts of a second.
func moment(_ text: String) -> Date? {
	(try? Date(text, strategy: Date.ISO8601FormatStyle(includingFractionalSeconds: true))) ?? (try? Date(text, strategy: .iso8601))
}

/// The Server as people read it. What stands behind the address opens it, so no page shows that.
func hostOf(_ serverUrl: String) -> String {
	guard let url = URLComponents(string: serverUrl), let host = url.host else { return "" }
	let usual = ["http": 80, "https": 443][url.scheme ?? ""]
	return url.port.flatMap { $0 == usual ? nil : "\(host):\($0)" } ?? host
}

extension AccountStatus {
	/// The name of the person, or the address if there is none.
	var displayName: String {
		guard let identity = displayIdentity else { return "" }
		return identity.name.isEmpty ? identity.email : identity.name
	}
}
