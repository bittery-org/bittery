import Testing
@testable import Bittery

@MainActor
struct PlacesTests {
	@Test func eachPlaceKeepsWhatIsOpenInIt() {
		let places = Places()
		places.open(.item("bank"))
		places.main = .search
		places.open(.item("mail"))
		places.open(.item("mail"))
		#expect(places[.search] == [.item("mail")])
		#expect(places.openItem(in: .search) == "mail")
		places.main = .items
		#expect(places.openItem(in: .items) == "bank")
	}

	@Test func anotherListOpensAtItsBeginningFromWhereverSomebodyIs() {
		let places = Places()
		places.open(.item("bank"))
		places.main = .search
		places.open(.item("mail"))
		places.show(.tag(tag: "Reisen"))
		#expect(places.main == .items)
		#expect(places.items == .tag(tag: "Reisen"))
		#expect(places[.items].isEmpty)
		#expect(places[.search] == [.item("mail")])
	}

	@Test func everyAccountHasPlacesOfItsOwnUntilItIsGone() {
		let places = PlacesOfAccounts()
		places["lena"].show(.vault(vaultId: "familie"))
		#expect(places["jonas"].items == .everything)
		#expect(places["lena"].items == .vault(vaultId: "familie"))
		places.forget(allBut: ["jonas"])
		#expect(places["lena"].items == .everything)
	}
}
