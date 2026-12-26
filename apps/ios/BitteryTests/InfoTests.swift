import Foundation
import Testing

/// iOS ends an app that uses one of these without saying why, and no compiler notices.
struct InfoTests {
	@Test(arguments: ["NSCameraUsageDescription", "NSFaceIDUsageDescription", "NSLocalNetworkUsageDescription"])
	func theAppSaysWhatItNeedsThisForInBothLanguages(key: String) throws { try check(.main, key) }

	/// The extension asks on its own.
	@Test(arguments: ["NSFaceIDUsageDescription", "NSLocalNetworkUsageDescription"])
	func theExtensionSaysItToo(key: String) throws {
		let plugIns = try #require(Bundle.main.builtInPlugInsURL)
		try check(try #require(Bundle(url: plugIns.appending(path: "BitteryAutoFill.appex"))), key)
	}

	private func check(_ bundle: Bundle, _ key: String) throws {
		#expect(bundle.infoDictionary?[key] is String)
		for language in ["de", "en"] {
			let folder = try #require(bundle.path(forResource: language, ofType: "lproj"))
			let texts = NSDictionary(contentsOfFile: "\(folder)/InfoPlist.strings")
			#expect((texts?[key] as? String)?.isEmpty == false)
		}
	}
}
