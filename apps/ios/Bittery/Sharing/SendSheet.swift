import LinkPresentation
import SwiftUI
import UIKit

/// The way in which people send something on their phone.
struct SendSheet: UIViewControllerRepresentable {
	let url: URL
	/// What stands above the ways to send it.
	var title = LocalizedStringResource.sharePageMetaTitle
	/// Only when it has really gone somewhere.
	let onSent: () -> Void

	func makeUIViewController(context: Context) -> UIActivityViewController {
		let sheet = UIActivityViewController(activityItems: [SentLink(url, String(localized: title))], applicationActivities: nil)
		// Its copy would stay in the clipboard, and the reading list opens the page.
		sheet.excludedActivityTypes = [.copyToPasteboard, .addToReadingList]
		sheet.completionWithItemsHandler = { _, isSent, _, _ in if isSent { onSent() } }
		return sheet
	}

	func updateUIViewController(_: UIActivityViewController, context: Context) {}
}

/// A link with words of its own. Without them iOS loads the page to have a title, and nobody but the other person opens it.
final class SentLink: NSObject, UIActivityItemSource {
	private let url: URL
	private let title: String

	init(_ url: URL, _ title: String) { (self.url, self.title) = (url, title) }

	func activityViewControllerPlaceholderItem(_: UIActivityViewController) -> Any { url }

	func activityViewController(_: UIActivityViewController, itemForActivityType _: UIActivity.ActivityType?) -> Any? { url }

	func activityViewControllerLinkMetadata(_: UIActivityViewController) -> LPLinkMetadata? {
		let words = LPLinkMetadata()
		words.title = title
		return words
	}
}
