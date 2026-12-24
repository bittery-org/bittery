import Foundation
import Testing
@testable import Bittery

struct KitTests {
	@Test(arguments: [
		("a", "A"), ("a3abcdefgh", "A3-ABCDEF-GH"), ("abcdefgh", "A3-ABCDEF-GH"), ("A3-ABCDEF-", "A3-ABCDEF"),
		("r1abcdefgh", "R1-ABCDEF-GH"), (" a3 abcdef ghijkl mnopq rstuv wxyz2 more", "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"),
	])
	func aSecretKeyGroupsItself(typed: String, shown: String) {
		#expect(PrintedKey.secret.grouped(typed) == shown)
		#expect(PrintedKey.secret.grouped(shown) == shown)
	}

	@Test func aKeyKnowsWhatIsMissingAndWhichSignsAreNeverPrinted() {
		#expect(PrintedKey.secret.missing(in: "A3-ABCDEF") == 21)
		#expect(PrintedKey.secret.missing(in: "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2") == 0)
		#expect(PrintedKey.secret.hasOnlyItsSigns("A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"))
		#expect(!PrintedKey.secret.hasOnlyItsSigns("A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ8"))
	}

	@Test func theCodeIsFoundInAKitThatWasSavedAsText() async throws {
		let file = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).txt")
		try Data("Notfall-Kit\nbittery:emergency-kit?v=1&k=abc und mehr".utf8).write(to: file)
		defer { try? FileManager.default.removeItem(at: file) }
		#expect(await KitFile.text(in: file) == "bittery:emergency-kit?v=1&k=abc")
	}
}
