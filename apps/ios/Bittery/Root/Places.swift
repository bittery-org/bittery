import SwiftUI

/// The three places of the app, in the bar for the thumb.
enum MainPlace: CaseIterable, Hashable {
	case items, security, team

	var label: LocalizedStringResource {
		switch self {
		case .items: .items
		case .security: .security
		case .team: .navItemTeam
		}
	}

	var sign: ImageResource {
		switch self {
		case .items: .lucideKeyRound
		case .security: .lucideShield
		case .team: .lucideUsers
		}
	}
}

/// What opens on top of a place.
enum Place: Hashable {
	case settings
	case trash
	case item(String)
}

/// Where somebody is. It holds IDs and never what lies behind them.
@MainActor @Observable
final class Places {
	var main = MainPlace.items { didSet { path = [] } }
	var path: [Place] = []
	/// Which Items stand on the first page.
	var items = ItemPlace.everything { didSet { path = [] } }

	var openItem: String? { if case .item(let id)? = path.last { id } else { nil } }
}
