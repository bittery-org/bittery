import SwiftUI

/// The Items of one place, and the ways to the other places. Core sorts them and says what stands above them.
@MainActor @Observable
final class ItemsModel {
	private(set) var list: ItemListProjection?
	private(set) var places: ItemPlacesProjection?
	/// Changes when somebody chooses another order, and then the list is asked for anew.
	private(set) var sorting: ItemSorting?
	let place: ItemPlace
	private let core: any CoreClient
	private let accountId: String
	private let store: UserDefaults

	init(
		core: any CoreClient, accountId: String, place: ItemPlace, sorting: ItemSorting? = nil, places: ItemPlacesProjection? = nil,
		store: UserDefaults = .standard
	) {
		(self.core, self.accountId, self.place, self.places, self.store) = (core, accountId, place, places, store)
		self.sorting = sorting ?? store.string(forKey: Self.key(place)).flatMap(ItemSorting.init)
	}

	/// This Device remembers the order, apart for the list of everything and for one Vault.
	private static func key(_ place: ItemPlace) -> String {
		if case .vault = place { "sorting.vault" } else { "sorting.list" }
	}

	var isInVault: Bool { if case .vault = place { true } else { false } }

	var sortings: [ItemSorting] { isInVault ? [.byUse, .byName, .byChange] : [.byVault, .byUse, .byName, .byChange] }

	var count: Int { list?.sections.reduce(0) { $0 + $1.items.count } ?? 0 }

	func vault(_ id: String) -> VaultProjection? { places?.vaults.first { $0.vaultId == id } }

	func choose(_ sorting: ItemSorting) {
		store.set(sorting.rawValue, forKey: Self.key(place))
		self.sorting = sorting
	}

	func watchList() async {
		// Days begin at midnight where the person is.
		let offset = TimeZone.current.secondsFromGMT() / 60
		await core.watch(.itemList(accountId: accountId, place: place, sorting: sorting, utcOffsetMinutes: offset)) {
			if case .itemList(let list)? = $0 { self.list = list } else { self.list = nil }
		}
	}

	func watchPlaces() async {
		await core.watch(.itemPlaces(accountId: accountId)) {
			if case .itemPlaces(let places)? = $0 { self.places = places } else { self.places = nil }
		}
	}

	func noteOpened() async {
		if case .vault(let id) = place { _ = await core.request(.noteVaultOpened(accountId: accountId, vaultId: id)) }
	}
}

extension ItemSorting {
	var label: LocalizedStringResource {
		switch self {
		case .byVault: .sortByVault
		case .byUse: .sortByUse
		case .byName: .sortByName
		case .byChange: .sortByChange
		}
	}
}

extension ItemHeading {
	var text: LocalizedStringResource {
		switch self {
		case .inVault: .vault
		case .letter(let letter): "\(letter)"
		case .today: .timeToday
		case .yesterday: .timeYesterday
		case .lastWeek: .timeLastWeek
		case .neverUsed: .usedNever
		case .month(let isNow, let month, let year):
			isNow ? .timeEarlierIn(month: Self.name(month, year, .dateTime.month(.wide))) : "\(Self.name(month, year, Self.isThisYear(year) ? .dateTime.month(.wide) : .dateTime.month(.wide).year()))"
		}
	}

	private static func isThisYear(_ year: Int) -> Bool { Calendar.current.component(.year, from: .now) == year }

	private static func name(_ month: Int, _ year: Int, _ format: Date.FormatStyle) -> String {
		Calendar(identifier: .gregorian).date(from: DateComponents(year: year, month: month, day: 15))?.formatted(format) ?? ""
	}
}
