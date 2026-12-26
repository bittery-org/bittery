import Foundation
import Testing
@testable import Bittery

/// The real Core through the real binding, with the real Keychain: JSON, threads, freeing.
struct RealCoreTests {
	private let folder = URL.temporaryDirectory.appending(path: UUID().uuidString)
	private let keys = AppleDeviceKeys(owner: "test.\(UUID().uuidString)")

	private func client() -> NativeCoreClient {
		NativeCoreClient { [folder, keys] in
			try await BitteryCore.open(config: CoreConfig(dataDir: folder.path, appVersion: "1.0.0"), keys: keys)
		}
	}

	private func clean() throws {
		try keys.forgetEverything()
		try FileManager.default.removeItem(at: folder)
	}

	private func first(_ core: NativeCoreClient) async throws -> RuntimeStatusProjection? {
		for try await projection in core.observe(.runtimeStatus(accountId: nil)) {
			if case .runtimeStatus(let status)? = projection { return status }
		}
		return nil
	}

	@Test(.timeLimit(.minutes(1))) func aNewDeviceHasNoAccountAndNobodyAnswersAtAClosedDoor() async throws {
		let core = client()
		#expect(try await first(core)?.accounts.isEmpty == true)
		let outcome = await core.request(
			.signIn(
				email: "lena@brandt.example", insecureTransportConfirmed: false, masterPassword: "correct horse battery",
				secretKey: "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2", serverUrl: "http://127.0.0.1:1"))
		guard case .failed(let error) = outcome else { return #expect(Bool(false), "Nobody is there") }
		#expect(error.code == .connectionRequired)
		await core.shutdown()
		try clean()
	}

	@Test(.timeLimit(.minutes(1))) func databasesThatCannotBeReadAreToldAndAResetOpensEmptyOnes() async throws {
		try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
		try Data("not a database".utf8).write(to: folder.appending(path: "replica.sqlite"))
		let core = client()
		await #expect { try await first(core) } throws: { ($0 as? CoreFailure)?.code == .storageUnavailable }
		guard case .succeeded(.localData) = await core.request(.inspectLocalData) else { return #expect(Bool(false)) }
		guard case .succeeded(.localDataReset) = await core.request(.resetLocalData) else { return #expect(Bool(false)) }
		#expect(try await first(core)?.accounts.isEmpty == true)
		await core.shutdown()
		try clean()
	}

	@Test(.timeLimit(.minutes(1))) func manyCanComeAndGo() async throws {
		let core = client()
		for _ in 0..<200 { #expect(try await first(core)?.accounts.isEmpty == true) }
		await core.shutdown()
		try clean()
	}
}
