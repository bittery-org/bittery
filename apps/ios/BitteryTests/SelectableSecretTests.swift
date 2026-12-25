import SwiftUI
import Testing
import UIKit
@testable import Bittery

@MainActor
struct SelectableSecretTests {
	@Test func aPartOfANoteFollowsTheRulesForASecret() {
		let view = SecretTextView()
		var copied: [String] = []
		view.put = { copied.append($0) }
		view.show("Tür 4711 äöü", .value, .large, .black)
		#expect(!view.canPerformAction(#selector(UIResponderStandardEditActions.copy(_:)), withSender: nil))
		view.selectedRange = NSRange(location: 4, length: 4)
		#expect(view.canPerformAction(#selector(UIResponderStandardEditActions.copy(_:)), withSender: nil))
		view.copy(nil)
		#expect(copied == ["4711"])
		// Nothing that would hand it to somebody else.
		for name in ["_share:", "_define:", "_translate:", "cut:", "_lookup:"] { #expect(!view.canPerformAction(Selector(name), withSender: nil)) }
		let menu = view.textView(view, editMenuForTextIn: view.selectedRange, suggestedActions: [UIAction(title: "Search") { _ in }])
		#expect(menu?.children.count == 2)
	}
}
