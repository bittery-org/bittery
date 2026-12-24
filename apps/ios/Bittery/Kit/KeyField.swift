import SwiftUI

/// The field for a key of the kit. It puts what somebody writes into the printed groups, and the caret stays
/// behind the same sign.
struct KeyField: View {
	let label: LocalizedStringResource
	let kind: PrintedKey
	@Binding var key: String
	var hint: LocalizedStringResource?
	var error: LocalizedStringResource?
	@State private var selection: TextSelection?

	var body: some View {
		Field(label: label, text: $key, placeholder: "\(kind.prefix)", hint: hint, error: error, writing: .secret, selection: $selection)
			// It is no word, and a keyboard must not learn it.
			.keyboardType(.asciiCapable)
			.textInputAutocapitalization(.characters)
			.autocorrectionDisabled()
			.privacySensitive()
			.onChange(of: key) { _, typed in group(typed) }
	}

	private func group(_ typed: String) {
		let grouped = kind.grouped(typed)
		if grouped == typed { return }
		// What is put in front moves the caret along.
		let signs = { (text: Substring) in text.count(where: PrintedKey.isSign) }
		let added = max(0, signs(grouped[...]) - signs(typed[...]))
		var left = signs(typed[..<caret(in: typed)]) + added
		key = grouped
		let place = grouped.indices.first { index in
			if left == 0 { return true }
			if PrintedKey.isSign(grouped[index]) { left -= 1 }
			return false
		}
		selection = TextSelection(insertionPoint: place ?? grouped.endIndex)
	}

	private func caret(in text: String) -> String.Index {
		guard case .selection(let range)? = selection?.indices, range.upperBound <= text.endIndex else { return text.endIndex }
		return range.upperBound
	}
}
