import UIKit
import UniformTypeIdentifiers

/// What somebody copies. A secret stays on this iPhone and goes after 30 seconds. iOS sees to that itself, also
/// when the app sleeps or is gone.
enum Clipboard {
	static let seconds = 30.0

	@MainActor
	static func copy(_ text: String, isSecret: Bool, now: Date = .now) {
		let options: [UIPasteboard.OptionsKey: Any] =
			isSecret ? [.localOnly: true, .expirationDate: now.addingTimeInterval(seconds)] : [:]
		UIPasteboard.general.setItems([[UTType.utf8PlainText.identifier: text]], options: options)
	}
}
