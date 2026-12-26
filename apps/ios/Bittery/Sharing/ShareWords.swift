import Foundation

/// "am Donnerstag, 31. Dezember um 10:24 Uhr", on the clock of the person who reads it.
func momentWord(_ date: Date) -> String {
	let time = date.formatted(date: .omitted, time: .shortened)
	if Calendar.current.isDateInToday(date) { return String(localized: .momentToday(time: time)) }
	return String(localized: .momentOn(date: date.formatted(.dateTime.weekday(.wide).day().month(.wide)), time: time))
}

extension ShareLinkSummary {
	var whoMay: LocalizedStringResource { allowedEmail.map { .shareOnly(people: $0) } ?? .shareAnyone }

	/// The same in as few words as a list of several has room for.
	var whoItIsFor: String { allowedEmail ?? String(localized: .shareAnyone) }

	/// How long it still opens something, or why it does not any more.
	func validity(now: Date = .now) -> LocalizedStringResource {
		switch status {
		case .expired: return .shareLinkExpired
		case .exhausted: return .shareLinkUsed
		case .revoked: return .shareLinkRevoked
		case .active: break
		}
		return timeLeft(until: expiresAt, now: now)
	}

	var opened: LocalizedStringResource { openedWord(accessCount) }
}

/// "noch 3 Tage"
func timeLeft(until text: String, now: Date = .now) -> LocalizedStringResource {
	guard let end = moment(text), end > now else { return .shareLinkExpired }
	let calendar = Calendar.current
	let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: end)).day ?? 0
	if days > 1 { return .shareLeftDays(count: "\(days)") }
	if days == 1 { return .shareLeftTomorrow }
	let hours = Int((end.timeIntervalSince(now) / 3_600).rounded())
	return hours < 1 ? .shareLeftMinutes : hours == 1 ? .shareLeftHour : .shareLeftHours(count: "\(hours)")
}

func openedWord(_ times: Int) -> LocalizedStringResource {
	switch times {
	case 0: .shareOpenedNever
	case 1: .shareOpenedOnce
	case 2: .shareOpenedTwice
	default: .shareOpenedTimes(count: "\(times)")
	}
}

/// The first names, and how many more there are.
func peopleWord(_ names: [String], shown: Int = 2) -> String {
	let all = names.count <= shown + 1 ? names : names.prefix(shown) + [String(localized: .morePeople(count: "\(names.count - shown)"))]
	return all.formatted(.list(type: .and))
}

extension Array where Element: Hashable {
	func uniqued() -> [Element] {
		var seen = Set<Element>()
		return filter { seen.insert($0).inserted }
	}
}
