import Foundation
import Testing
@testable import Bittery

struct ProtocolTests {
	@Test func aRequestHasTheSpellingOfTheRuntime() throws {
		let json = try JSONEncoder().encode(RuntimeRequest.quickUnlock(accountId: "account", masterPassword: "correct horse"))
		let fields = try JSONDecoder().decode([String: String].self, from: json)
		#expect(fields == ["type": "quickUnlock", "accountId": "account", "masterPassword": "correct horse"])
	}

	@Test func whatMayBeLeftOutHasItsUsualValue() throws {
		let json = """
			{"type":"runtimeStatus","value":{"accountId":null,"closed":false,"revision":"18446744073709551615",
			"accounts":[{"accountId":"a","access":"signedOut","replicaRevision":"0"}]}}
			"""
		guard case .runtimeStatus(let status) = try JSONDecoder().decode(RuntimeProjection.self, from: Data(json.utf8))
		else { return }
		#expect(status.revision == "18446744073709551615")
		#expect(status.accounts.first?.access == .signedOut)
		#expect(status.accounts.first?.unsavedChanges == 0)
	}

	@Test func nothingPrintedOrDumpedShowsAValue() {
		let request = RuntimeRequest.quickUnlock(accountId: "account", masterPassword: "correct horse")
		var dumped = ""
		dump(request, to: &dumped)
		for text in ["\(request)", String(reflecting: request), dumped, String(reflecting: [request])] {
			#expect(!text.contains("correct horse"))
		}
	}
}
