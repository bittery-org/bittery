import SwiftUI

extension Text {
	/// Shows a text exactly as it is written, without reading it as Markdown.
	init(_ text: LocalizedStringResource) { self.init(verbatim: String(localized: text)) }
}
