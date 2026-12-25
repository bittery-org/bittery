import Testing
@testable import Bittery

@MainActor
struct VersionTests {
	private func item(own: PublicLoginItemData, differs: [String]) -> ItemProjection {
		var theirs = PublicLoginItemData(title: "Shop")
		(theirs.password, theirs.username) = ("theirs", "lena")
		return ItemProjection(
			accountId: "lena", changedBy: .member(name: "Jonas Brandt"), createdAt: "", data: .login(data: theirs), favorite: false,
			hasTotp: true, itemId: "shop",
			ownVersion: OwnVersion(changedAt: "2026-12-24T20:00:00Z", data: .login(data: own), differs: differs, hasTotp: true, operationId: "1"),
			status: .authoritative, updatedAt: "2026-12-24T19:00:00Z", vaultId: "familie")
	}

	@Test func onlyWhatDiffersIsAQuestionInTheOrderOfAnOpenItem() {
		var own = PublicLoginItemData(title: "Shop")
		own.password = "mine"
		let fields = item(own: own, differs: ["password", "username"]).differingFields
		#expect(fields.map(\.id) == ["username", "password"])
		#expect(fields[0].own == String(localized: .versionNothing))
		#expect(fields[0].theirs == "lena")
		#expect(fields[1].own == "mine")
		#expect(fields[1].isSecret)
	}

	@Test func whatNobodyCanSeeIsNamedAndNotShown() {
		let fields = item(own: PublicLoginItemData(title: "Shop"), differs: ["totpSecret", "somethingNew"]).differingFields
		#expect(fields.map(\.id) == ["totpSecret", "somethingNew"])
		#expect(fields[0].own == String(localized: .versionOwnDiffers))
		#expect(fields[0].theirs == String(localized: .versionTheirsDiffers))
		#expect(fields[1].label == "somethingNew")
	}
}
