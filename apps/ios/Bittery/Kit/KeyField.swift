import SwiftUI

/// The field for a key of the kit. It puts what somebody writes into the printed groups.
struct KeyField: View {
	let label: LocalizedStringResource
	let kind: PrintedKey
	@Binding var key: String
	var hint: LocalizedStringResource?
	var error: LocalizedStringResource?

	var body: some View {
		Field(label: label, text: $key, placeholder: "\(kind.prefix)", hint: hint, error: error, writing: .secret)
			// It is no word, and a keyboard must not learn it.
			.keyboardType(.asciiCapable)
			.textInputAutocapitalization(.characters)
			.autocorrectionDisabled()
			.privacySensitive()
			.onChange(of: key) { before, typed in key = kind.grouped(typed, after: before) }
	}
}
