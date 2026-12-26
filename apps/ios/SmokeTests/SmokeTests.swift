import XCTest

/// The app as it is published, against a real Server: sign in, make a login, lock, unlock, find it again, sign out. It
/// knows only what somebody sees. `apps/ios/smoke-test.sh` starts it.
@MainActor
final class SmokeTests: XCTestCase {
	private static let patience: TimeInterval = 30
	private let app = XCUIApplication()

	private func see(_ what: XCUIElement) throws -> XCUIElement {
		guard what.waitForExistence(timeout: Self.patience) else { throw Unseen(what: "\(what)") }
		return what
	}

	private func press(_ name: String) throws {
		let button = try see(app.buttons[name].firstMatch)
		// The first Items may still be on their way, and nobody can make one before.
		let isReady = XCTNSPredicateExpectation(predicate: NSPredicate(format: "isEnabled == true"), object: button)
		guard XCTWaiter().wait(for: [isReady], timeout: Self.patience) == .completed else { throw Unseen(what: "\(name) ready") }
		button.tap()
	}

	/// An app that has just started draws a field before it takes a finger, so this taps until the field has the keyboard.
	private func write(_ text: String, into field: XCUIElement) throws {
		_ = try see(field)
		let end = Date.now + Self.patience
		while !hasKeyboard(field) {
			if Date.now > end { throw Unseen(what: "the keyboard of \(field)") }
			field.tap()
		}
		field.typeText(text)
	}

	private func hasKeyboard(_ field: XCUIElement) -> Bool {
		let focus = XCTNSPredicateExpectation(predicate: NSPredicate(format: "hasKeyboardFocus == true"), object: field)
		return XCTWaiter().wait(for: [focus], timeout: 3) == .completed
	}

	/// Goes on with the keyboard. The page before has a field as well, so `headline` says that this one is there.
	private func answer(_ headline: String, _ text: String, isSecret: Bool = false) throws {
		_ = try see(app.staticTexts[headline].firstMatch)
		try write(text + "\n", into: (isSecret ? app.secureTextFields : app.textFields).firstMatch)
	}

	private func seeText(with title: String) throws {
		_ = try see(app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", title)).firstMatch)
	}

	private func openMenu() throws {
		try see(app.descendants(matching: .any).matching(NSPredicate(format: "label ENDSWITH %@", ", account and settings")).firstMatch).tap()
	}

	func testSomebodySignsInMakesALoginAndFindsItAgain() throws {
		continueAfterFailure = false
		let given = ProcessInfo.processInfo.environment
		func value(_ name: String) throws -> String { try XCTUnwrap(given[name], "\(name) is missing") }
		let server = try value("BITTERY_SERVER"), password = try value("BITTERY_PASSWORD")
		app.launchArguments = ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
		app.launch()

		try answer("Where is your Bittery?", server)
		// Without encryption Bittery asks first, but not for a Server on the same computer.
		if !app.staticTexts["Welcome back"].firstMatch.waitForExistence(timeout: 10) {
			// The switch itself: its row does not react to a finger.
			try see(app.switches.firstMatch.switches.firstMatch).tap()
			try press("Continue")
		}
		try answer("Welcome back", value("BITTERY_EMAIL"))
		try answer("Your Secret Key", value("BITTERY_SECRET_KEY"))
		try answer("Finally, your password", password, isSecret: true)

		// Stands at the top of the list, where it is in sight.
		let title = "A smoke test \(Int(Date.now.timeIntervalSince1970))"
		try press("New item")
		try write(title, into: app.textFields["Name"].firstMatch)
		try press("Save")
		try seeText(with: title)
		// The new Item lies on top of its list.
		try see(app.navigationBars.buttons.firstMatch).tap()

		try openMenu()
		try press("Lock Bittery")
		try write(password + "\n", into: app.secureTextFields.firstMatch)
		try seeText(with: title)

		try openMenu()
		try press("Sign out")
		_ = try see(app.staticTexts["Sign out of this device?"].firstMatch)
		try press("Sign out")
		_ = try see(app.staticTexts["Where is your Bittery?"].firstMatch)
	}
}

private struct Unseen: LocalizedError {
	let what: String
	var errorDescription: String? { "Nobody sees \(what)" }
}
