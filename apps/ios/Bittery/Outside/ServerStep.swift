import SwiftUI

/// The first question of an app that did not come from a Server: where is it?
struct ServerStep: View {
	@State private var address = ""

	var body: some View {
		OutsidePage {
			PageHead(title: .serverStepTitle, text: .serverStepText, step: (1, of: 4))
			Field(label: .serverStepAddress, text: $address, placeholder: .serverStepPlaceholder)
				.keyboardType(.URL)
				.textContentType(.URL)
				.textInputAutocapitalization(.never)
				.autocorrectionDisabled()
				.submitLabel(.continue)
			Button {} label: { Text(.outsideContinue) }.bitteryButton(.main, .wide).padding(.top, 12)
		}
	}
}
