import CoreGraphics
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

	@Test func aKeyGroupsItselfAtItsEndAndLeavesTheMiddleAlone() {
		let key = PrintedKey.secret
		#expect(key.grouped("A3-ABCDEFG", after: "A3-ABCDEF") == "A3-ABCDEF-G")
		#expect(key.grouped("A3-ABCDEF-", after: "A3-ABCDEF-G") == "A3-ABCDEF")
		#expect(key.grouped("abcdefgh", after: "") == "A3-ABCDEF-GH")
		#expect(key.grouped("A3-ABDEF-GH", after: "A3-ABCDEF-GH") == "A3-ABDEF-GH")
		#expect(key.grouped("A3-ABXDEF-GH", after: "A3-ABDEF-GH") == "A3-ABXDEF-GH")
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

	@Test func theCodeIsFoundInTheKeywordsOfAPDF() async throws {
		let file = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).pdf")
		defer { try? FileManager.default.removeItem(at: file) }
		let text = "bittery:emergency-kit?v=1&k=\(String(repeating: "ABCDEF2345", count: 16))"
		for (keywords, found) in [(text, text), ("bittery, invoice", nil)] {
			var page = CGRect(x: 0, y: 0, width: 595, height: 842)
			let paper = try #require(CGContext(file as CFURL, mediaBox: &page, [kCGPDFContextKeywords: keywords] as CFDictionary))
			paper.beginPDFPage(nil)
			paper.endPDFPage()
			paper.closePDF()
			#expect(await KitFile.text(in: file) == found)
		}
	}
}
