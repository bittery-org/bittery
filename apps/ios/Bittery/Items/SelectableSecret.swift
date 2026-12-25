import SwiftUI
import UIKit

/// A note of which somebody can take a part. The copy of iOS would stay in the clipboard and reach other devices, so
/// this one follows the rules for a secret. There is nothing else in the menu: no search, no translation, no sharing.
struct SelectableSecret: UIViewRepresentable {
	let text: String
	let writing: Writing
	@Environment(\.dynamicTypeSize) private var typeSize
	@Environment(\.look) private var look

	func makeUIView(context _: Context) -> SecretTextView { SecretTextView() }

	func updateUIView(_ view: SecretTextView, context _: Context) { view.show(text, writing, typeSize, UIColor(look.ink)) }

	func sizeThatFits(_ proposal: ProposedViewSize, uiView view: SecretTextView, context _: Context) -> CGSize? {
		let width = proposal.replacingUnspecifiedDimensions().width
		return CGSize(width: width, height: view.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude)).height)
	}
}

final class SecretTextView: UITextView, UITextViewDelegate {
	var put: (String) -> Void = { Clipboard.copy($0, isSecret: true) }

	init() {
		super.init(frame: .zero, textContainer: nil)
		(isEditable, isScrollEnabled, backgroundColor, dataDetectorTypes) = (false, false, .clear, [])
		(textContainerInset, textContainer.lineFragmentPadding) = (.zero, 0)
		textDragInteraction?.isEnabled = false
		delegate = self
		setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
	}

	@available(*, unavailable)
	required init?(coder _: NSCoder) { nil }

	func show(_ text: String, _ writing: Writing, _ typeSize: DynamicTypeSize, _ color: UIColor) {
		let next = NSAttributedString(string: text, attributes: writing.attributes(typeSize, color))
		if attributedText != next { attributedText = next }
	}

	override func canPerformAction(_ action: Selector, withSender _: Any?) -> Bool {
		switch action {
		case #selector(copy(_:)): selectedRange.length > 0
		case #selector(selectAll(_:)): selectedRange.length < (text as NSString).length
		default: false
		}
	}

	override func copy(_: Any?) { put((text as NSString).substring(with: selectedRange)) }

	func textView(_: UITextView, editMenuForTextIn _: NSRange, suggestedActions _: [UIMenuElement]) -> UIMenu? {
		UIMenu(children: [
			UIAction(title: String(localized: .itemCopy)) { [weak self] _ in self?.copy(nil) },
			UICommand(title: String(localized: .itemSelectAll), action: #selector(selectAll(_:))),
		])
	}
}
