import Foundation

/// Which Account the app shows. It belongs to the app and not to Core, and it may point to one that is gone.
@MainActor
protocol ActiveAccount: AnyObject {
	var id: String? { get set }
}

final class StoredActiveAccount: ActiveAccount {
	var id: String? {
		get { Home.settings.string(forKey: "activeAccount") }
		set { Home.settings.set(newValue, forKey: "activeAccount") }
	}
}

extension [AccountStatus] {
	/// Without a pointer to one that is here, the first one counts that nobody has to sign in to.
	func active(_ id: String?) -> AccountStatus? { first { $0.accountId == id } ?? first { $0.access != .signedOut } ?? first }
}
