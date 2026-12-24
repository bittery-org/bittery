import Foundation
import Testing

/// iOS ends an app that uses one of these without saying why, and no compiler notices.
struct InfoTests {
	@Test(arguments: ["NSCameraUsageDescription", "NSFaceIDUsageDescription", "NSLocalNetworkUsageDescription"])
	func theAppSaysWhatItNeedsThisForInBothLanguages(key: String) throws {
		#expect(Bundle.main.infoDictionary?[key] is String)
		for language in ["de", "en"] {
			let folder = try #require(Bundle.main.path(forResource: language, ofType: "lproj"))
			let texts = NSDictionary(contentsOfFile: "\(folder)/InfoPlist.strings")
			#expect((texts?[key] as? String)?.isEmpty == false)
		}
	}
}
