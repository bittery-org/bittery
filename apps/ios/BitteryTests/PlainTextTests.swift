import SwiftUI
import Testing
@testable import Bittery

@MainActor
struct PlainTextTests {
	@Test func aTextStandsThereAsItIsWritten() {
		let text = LocalizedStringResource.searchInVault(vault: "**Familie** und [Haus](a)")
		#expect(Text(text) == Text(verbatim: String(localized: text)))
	}
}
