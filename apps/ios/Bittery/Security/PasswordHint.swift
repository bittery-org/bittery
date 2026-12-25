import SwiftUI

/// Below the steps of an open Item: that its password is a bad one, and the way to change it.
struct PasswordHint: View {
	let security: SecurityModel
	let itemId: String
	let onChange: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		if let said {
			HStack(alignment: .firstTextBaseline, spacing: 8) {
				Sign(.lucideTriangleAlert, size: 16).foregroundStyle(look.dangerInk).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
				Text(said).writing(.small).foregroundStyle(look.inkSoft)
				Spacer(minLength: 8)
				Button(action: onChange) {
					Text(.passwordChangeNow).writing(.small.medium).foregroundStyle(look.brand).frame(minHeight: 44).contentShape(.rect)
				}
				.buttonStyle(PressedStyle())
			}
			.padding(.horizontal, 16)
		}
	}

	private var said: LocalizedStringResource? {
		switch security.group(of: itemId)?.problem {
		case .leaked: .passwordLeaked
		case .reused: .passwordReused
		case .weak: .passwordGuessable
		case nil: security.whoSaw(itemId).map { .passwordSeen(name: firstName($0.name)) }
		}
	}
}
