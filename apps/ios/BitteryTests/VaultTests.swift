import Foundation
import Testing
import UIKit
@testable import Bittery

@MainActor
struct VaultTests {
	private actor VaultCore: CoreClient {
		private(set) var requests: [RuntimeRequest] = []
		private var answers: [RuntimeOutcome]

		init(_ answers: [RuntimeOutcome] = []) { self.answers = answers }

		func request(_ request: RuntimeRequest) async -> RuntimeOutcome {
			requests.append(request)
			// Nobody has prepared an answer.
			return answers.isEmpty ? .failed(RuntimeError(code: .invariantViolation, message: "")) : answers.removeFirst()
		}

		func request(_ request: RuntimeRequest, file _: Int32) async -> RuntimeOutcome { await self.request(request) }

		nonisolated func observe(_: ObservationRequest) -> AsyncThrowingStream<RuntimeProjection?, any Error> { AsyncThrowingStream { _ in } }
	}

	private func store() -> UserDefaults {
		let name = "test.\(UUID().uuidString)"
		return UserDefaults(suiteName: name)!
	}

	private func deeds(_ core: VaultCore, _ messages: Messages = Messages()) -> VaultDeeds {
		VaultDeeds(core: core, accountId: "lena", messages: messages, memory: VaultMemory(accountId: "lena", store: store()))
	}

	private func person(_ id: String, _ name: String, role: VaultRole = .member, isYou: Bool = false) -> VaultMemberProjection {
		VaultMemberProjection(email: "\(id)@brandt.example", isYou: isYou, name: name, role: role, userId: id)
	}

	private func vault(due: Bool = false, _ others: [VaultMemberProjection] = []) -> VaultProjection {
		VaultProjection(
			color: .blue, icon: "house", keyRotationDue: due, members: [person("lena", "Lena Brandt", role: .owner, isYou: true)] + others,
			name: "Haus", role: .owner, shortForm: "HS", vaultId: "haus", vaultType: .team)
	}

	/// The Trash goes with the Vault, and whoever only sees the list does not know of it.
	@Test func whatLiesInTheTrashIsCountedBeforeAVaultIsDeleted() async {
		let core = VaultCore([.succeeded(.vaultItemsCounted(items: 0, trashed: 3)), .failed(RuntimeError(code: .accountLocked, message: ""))])
		let (deeds, haus) = (deeds(core), vault())
		#expect(await deeds.goesWith(haus) == VaultDeeds.Goes(items: 0, trashed: 3))
		#expect(await deeds.goesWith(haus) == nil)
		#expect(await core.requests.first == .countVaultItems(accountId: "lena", vaultId: "haus"))
		func words(_ items: Int, _ trashed: Int) -> String { VaultDeeds.Goes(items: items, trashed: trashed).words.key }
		#expect(words(0, 0) == "vault_delete_empty" && words(1, 0) == "vault_delete_one" && words(2, 0) == "vault_delete_many")
		#expect(VaultDeeds.Goes(items: 0, trashed: 0).sentence(for: 3) == "\(String(localized: .vaultDeleteEmpty)).")
		#expect(VaultDeeds.Goes(items: 0, trashed: 1).sentence(for: 3).contains("3"))
		#expect(words(0, 1) == "vault_delete_only_trash_one" && words(0, 3) == "vault_delete_only_trash" && words(2, 3) == "vault_delete_with_trash")
	}

	@Test func onlyWhatThePersonHasReadIsDeleted() async {
		let core = VaultCore([
			.failed(RuntimeError(code: .vaultHasChanged, message: "")), .succeeded(.vaultDeletionAccepted(operationId: "1", replicaRevision: "1", vaultId: "haus")),
		])
		let deeds = deeds(core)
		#expect(await !deeds.delete(vault(), VaultDeeds.Goes(items: 2, trashed: 3)))
		#expect(await deeds.delete(vault(), VaultDeeds.Goes(items: 4, trashed: 3)))
		#expect(await core.requests == [
			.deleteVault(accountId: "lena", items: 2, trashed: 3, vaultId: "haus"), .deleteVault(accountId: "lena", items: 4, trashed: 3, vaultId: "haus")
		])
	}

	@Test func onlyWhatSomebodyHasChangedIsSent() async {
		let core = VaultCore([.succeeded(.vaultUpdateAccepted(operationId: "1", replicaRevision: "1", vaultId: "haus"))])
		var look = VaultLook(vault())
		(look.name, look.shortForm) = ("Zuhause", "")
		#expect(await deeds(core).change(vault(), to: look, picture: nil, isPictureGone: false))
		#expect(await core.requests == [
			.updateVault(accountId: "lena", color: nil, icon: .unchanged, name: "Zuhause", shortForm: .clear, vaultId: "haus")
		])
	}

	@Test func aPictureThatTheServerRefusesLeavesTheWholeVaultAsItWas() async throws {
		let core = VaultCore([.failed(RuntimeError(code: .sizeRejected, message: ""))])
		var look = VaultLook(vault())
		look.name = "Zuhause"
		let picture = try #require(OwnPicture(photo(width: 40, height: 20)))
		#expect(await !deeds(core).change(vault(), to: look, picture: picture, isPictureGone: false))
		#expect(await core.requests.count == 1)
	}

	@Test func aChosenPictureIsASmallSquareWithoutItsOrigin() throws {
		let picture = try #require(OwnPicture(photo(width: 3000, height: 1500)))
		#expect(picture.image.size == CGSize(width: 512, height: 512))
		let bytes = try #require(Data(base64Encoded: picture.text))
		let source = try #require(CGImageSourceCreateWithData(bytes as CFData, nil))
		let about = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
		#expect(about?[kCGImagePropertyGPSDictionary] == nil)
		#expect(OwnPicture(Data("no picture".utf8)) == nil)
	}

	/// A photo that says where it was taken.
	private func photo(width: Int, height: Int) -> Data {
		let format = UIGraphicsImageRendererFormat()
		format.scale = 1
		let image = UIGraphicsImageRenderer(size: CGSize(width: width, height: height), format: format).image { context in
			UIColor.orange.setFill()
			context.fill(CGRect(x: 0, y: 0, width: width, height: height))
		}
		let data = NSMutableData()
		let sink = CGImageDestinationCreateWithData(data, "public.jpeg" as CFString, 1, nil)!
		CGImageDestinationAddImage(sink, image.cgImage!, [
			kCGImagePropertyGPSDictionary: [kCGImagePropertyGPSLatitude: 52.5, kCGImagePropertyGPSLatitudeRef: "N"]
		] as CFDictionary)
		CGImageDestinationFinalize(sink)
		return data as Data
	}

	@Test func whoeverIsNotConfirmedIsSeenBeforeTheKeyIsReplaced() async {
		let confirmed = RuntimeResponse.vaultMembersConfirmed(accountId: "lena", vaultId: "haus")
		let core = VaultCore([.failed(RuntimeError(code: .vaultMembersChanged, message: "")), .succeeded(confirmed)])
		let deeds = deeds(core)
		var eva = person("eva", "Eva Falk")
		eva.isUnconfirmed = true
		let now = vault(due: true, [person("jonas", "Jonas Brandt"), eva])
		var looked = false
		await deeds.replaceKey(of: now) { looked = true }
		#expect(looked)
		#expect(now.strangers == [eva])
		// Without a new key to come nobody is asked.
		#expect(vault(now.members).strangers.isEmpty)
		await deeds.confirm(now.strangers, in: now)
		#expect(await core.requests.last == .confirmVaultMembers(accountId: "lena", userIds: ["eva"], vaultId: "haus"))
	}

	@Test func whatNobodyCouldOpenIsAskedAboutFirst() async {
		let core = VaultCore([.succeeded(.vaultKeyLeavesUnreadable(count: 2, vaultId: "haus")), .succeeded(.vaultKeyReplaced(vaultId: "haus"))])
		let deeds = deeds(core)
		await deeds.replaceKey(of: vault(due: true)) {}
		#expect(deeds.unreadable?.count == 2)
		await deeds.replaceKey(of: vault(due: true), leaving: 2) {}
		#expect(await core.requests.last == .replaceVaultKey(acceptedUnreadable: 2, accountId: "lena", vaultId: "haus"))
	}

	@Test func whatIsRememberedOutlivesTheAppAndGoesWithTheSignOut() {
		let store = store()
		VaultMemory(accountId: "lena", store: store).refuse("key-1")
		#expect(VaultMemory(accountId: "lena", store: store).isRefused("key-1"))
		VaultMemory.forget(allBut: ["lena"], store: store)
		#expect(VaultMemory(accountId: "lena", store: store).isRefused("key-1"))
		VaultMemory.forget(allBut: ["other"], store: store)
		#expect(!VaultMemory(accountId: "lena", store: store).isRefused("key-1"))
	}

	@Test func theNameSuggestsASignUntilSomebodyChoosesOne() async {
		let core = VaultCore([.succeeded(.vaultIconSuggested(icon: "car"))])
		let model = VaultFormModel(core: core, accountId: "lena", deeds: deeds(core), vault: nil, nextColor: .red)
		model.look.name = "Auto"
		await model.suggestIcon()
		#expect(model.look.icon == "car" && model.look.color == .red)
		model.look.icon = "leaf"
		model.look.name = "Autos"
		await model.suggestIcon()
		#expect(model.look.icon == "leaf")
		#expect(await core.requests.count == 1)
	}

	@Test func aShortFormHasTwoToFiveLettersOrDigits() async {
		#expect(VaultFormModel.shortForm("a-b 1cdef") == "AB1CD")
		let core = VaultCore()
		let model = VaultFormModel(core: core, accountId: "lena", deeds: deeds(core), vault: nil, nextColor: .teal)
		(model.look.name, model.look.shortForm) = ("Auto", "A")
		#expect(await model.save(isThere: { _ in true }) == nil)
		#expect(model.isShortFormWrong)
		model.look.shortForm = "AU"
		#expect(!model.isShortFormWrong)
	}
}
