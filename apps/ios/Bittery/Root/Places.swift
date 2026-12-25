import SwiftUI

/// The places of the app, in the bar for the thumb.
enum MainPlace: CaseIterable, Hashable {
	case items, security, team, search

	var label: LocalizedStringResource {
		switch self {
		case .items: .items
		case .security: .security
		case .team: .navItemTeam
		case .search: .search
		}
	}

	var sign: ImageResource {
		switch self {
		case .items: .lucideKeyRound
		case .security: .lucideShield
		case .team: .lucideUsers
		case .search: .lucideSearch
		}
	}
}

/// What opens on top of a place.
enum Place: Hashable {
	case settings
	/// The settings with the list of devices open.
	case devices
	case trash
	/// Every link that this person has made.
	case links
	case item(String)
	case person(String)
	/// What somebody could see who is gone.
	case former(String)
	/// The way to a better password for an Item.
	case newPassword(String)
}

/// Every Account has places of its own. While one page goes and the other one comes both are there, and neither
/// may ask for something of the other.
@MainActor
final class PlacesOfAccounts {
	private var known: [String: Places] = [:]

	subscript(accountId: String) -> Places {
		if let places = known[accountId] { return places }
		let places = Places()
		known[accountId] = places
		return places
	}

	func forget(allBut accountIds: some Sequence<String>) {
		let here = Set(accountIds)
		known = known.filter { here.contains($0.key) }
	}
}

/// Where somebody is. It holds IDs and never what lies behind them.
@MainActor @Observable
final class Places {
	var main = MainPlace.items
	/// Each place keeps what is open in it.
	private var paths: [MainPlace: [Place]] = [:]
	/// Which Items stand on the first page.
	private(set) var items = ItemPlace.everything

	subscript(main: MainPlace) -> [Place] {
		get { paths[main] ?? [] }
		set { paths[main] = newValue }
	}

	/// Goes to a list, wherever somebody is.
	func show(_ items: ItemPlace) {
		self.items = items
		self[.items] = []
		main = .items
	}

	/// Opens something where somebody is.
	func open(_ place: Place) { if self[main].last != place { self[main].append(place) } }

	func openItem(in main: MainPlace) -> String? { if case .item(let id)? = self[main].last { id } else { nil } }
}
