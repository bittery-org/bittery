import SwiftUI

/// The field for a key of the kit. It puts what somebody writes into the printed groups.
struct KeyField: View {
	let label: LocalizedStringResource
	let kind: PrintedKey
	@Binding var key: String
	var hint: LocalizedStringResource?
	var error: LocalizedStringResource?
	@Environment(\.isSceneCaptured) private var isCaptured

	var body: some View {
		Field(label: label, text: $key, placeholder: "\(kind.prefix)", hint: hint, error: error, writing: .secret, isHidden: isCaptured && !key.isEmpty)
			// It is no word, and a keyboard must not learn it.
			.keyboardType(.asciiCapable)
			.textInputAutocapitalization(.characters)
			.privacySensitive()
			.onChange(of: key) { before, typed in key = kind.grouped(typed, after: before) }
	}
}
