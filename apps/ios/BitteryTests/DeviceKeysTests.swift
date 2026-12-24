import Foundation
import Testing
@testable import Bittery

struct DeviceKeysTests {
	private let keys = AppleDeviceKeys(owner: "test.\(UUID().uuidString)")
	private let secret = Data("A3-SECRET".utf8)

	@Test func theKeyOfTheDeviceOpensWhatItSealedAndNothingOpensWithoutIt() throws {
		let sealed = try keys.seal(plain: secret)
		#expect(sealed.range(of: secret) == nil)
		#expect(try keys.unseal(sealed: sealed) == secret)
		try keys.forgetEverything()
		#expect(throws: KeyError.Invalidated) { try keys.unseal(sealed: sealed) }
		_ = try keys.seal(plain: secret)
		#expect(throws: KeyError.Invalidated) { try keys.unseal(sealed: sealed) }
		try keys.forgetEverything()
	}

	@Test func aKeyBehindAFaceThatIsGoneIsToldAsInvalidated() async {
		await #expect(throws: KeyError.Invalidated) {
			try await keys.unsealWithBiometrics(accountId: "nobody", sealed: secret, promptMessage: "")
		}
	}
}
