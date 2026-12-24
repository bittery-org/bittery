import SwiftUI

/// What the app says about something that just happened. There is only ever one, and it goes by itself.
@MainActor @Observable
final class Messages {
	struct Message: Equatable {
		let id = UUID()
		let text: LocalizedStringResource
		var isProblem = false
	}

	fileprivate(set) var shown: Message?

	func say(_ text: LocalizedStringResource) { show(Message(text: text)) }

	func problem(_ text: LocalizedStringResource) { show(Message(text: text, isProblem: true)) }

	private func show(_ message: Message) {
		shown = message
		AccessibilityNotification.Announcement(String(localized: message.text)).post()
	}
}

extension View {
	/// Floats above the bar for the thumb.
	func showing(_ messages: Messages) -> some View { modifier(ShownMessages(messages: messages)) }
}

private struct ShownMessages: ViewModifier {
	let messages: Messages
	@Environment(\.look) private var look

	func body(content: Content) -> some View {
		content.overlay(alignment: .bottom) {
			if let message = messages.shown {
				HStack(spacing: 8) {
					Sign(message.isProblem ? .lucideCircleAlert : .lucideCheck, size: 16)
						.foregroundStyle(message.isProblem ? look.dangerInk : look.good)
					Text(message.text).writing(.small.medium)
				}
				.padding(.horizontal, 16)
				.frame(minHeight: 40)
				.surface(RoundedRectangle(cornerRadius: 20), look.lift, look.shadowRaise)
				.padding(.horizontal, 16)
				.padding(.bottom, 88)
				.accessibilityHidden(true)
				.onTapGesture { messages.shown = nil }
				.transition(.move(edge: .bottom).combined(with: .opacity))
				.id(message.id)
				.task(id: message.id) {
					try? await Task.sleep(for: .seconds(3.6))
					if !Task.isCancelled { messages.shown = nil }
				}
			}
		}
		.animation(Sizes.easeMove(Sizes.durationSlow), value: messages.shown)
	}
}
