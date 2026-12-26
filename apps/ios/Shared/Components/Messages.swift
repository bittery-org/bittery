import SwiftUI

/// What the app says about something that just happened. There is only ever one, and it goes by itself.
@MainActor @Observable
final class Messages {
	struct Message: Equatable {
		let id = UUID()
		let text: LocalizedStringResource
		var isProblem = false
		/// Takes back what just happened.
		var undo: (@MainActor () -> Void)?
		/// Until something else is said, for work that takes its time.
		var stays = false
		/// Then a Lock does not take it away.
		var namesNothing = false

		static func == (one: Self, other: Self) -> Bool { one.id == other.id }
	}

	fileprivate(set) var shown: Message?
	private var isOver = false

	func say(_ text: LocalizedStringResource, stays: Bool = false, undo: (@MainActor () -> Void)? = nil) {
		show(Message(text: text, undo: undo, stays: stays))
	}

	func problem(_ text: LocalizedStringResource, namesNothing: Bool = false) { show(Message(text: text, isProblem: true, namesNothing: namesNothing)) }

	/// Those for whoever comes next. Here nothing more is said: an answer can come after the Lock, and its words can name
	/// an Item.
	func next() -> Messages {
		let next = Messages()
		if let shown, shown.namesNothing { next.show(shown) }
		(shown, isOver) = (nil, true)
		return next
	}

	private func show(_ message: Message) {
		if isOver { return }
		shown = message
		AccessibilityNotification.Announcement(String(localized: message.text)).post()
	}
}

extension EnvironmentValues {
	@Entry var messages: Messages?
}

extension View {
	/// Floats above the bar for the thumb.
	func showing(_ messages: Messages) -> some View { modifier(ShownMessages(messages: messages, bottom: 88)).environment(\.messages, messages) }

	/// The same on a sheet, which lies above the page and everything it says.
	func showingMessages() -> some View { modifier(MessagesOnSheet()) }
}

private struct MessagesOnSheet: ViewModifier {
	@Environment(\.messages) private var messages

	func body(content: Content) -> some View {
		if let messages { content.modifier(ShownMessages(messages: messages, bottom: 24)) } else { content }
	}
}

private struct ShownMessages: ViewModifier {
	let messages: Messages
	let bottom: CGFloat
	@Environment(\.look) private var look

	func body(content: Content) -> some View {
		content.overlay(alignment: .bottom) {
			if let message = messages.shown {
				HStack(spacing: 8) {
					if message.stays { Spinner().foregroundStyle(look.inkQuiet) } else {
						Sign(message.isProblem ? .lucideCircleAlert : .lucideCheck, size: 16)
							.foregroundStyle(message.isProblem ? look.dangerInk : look.good)
					}
					Text(message.text).writing(.small.medium)
					if let undo = message.undo {
						Button {
							messages.shown = nil
							undo()
						} label: { Text(.undo).writing(.small.strong).foregroundStyle(look.brand).frame(minHeight: 44).contentShape(.rect) }
						.buttonStyle(PressedStyle())
						.padding(.leading, 6)
					}
				}
				.padding(.horizontal, 16)
				.padding(.vertical, 8)
				.frame(minHeight: 40)
				.floating(.rect(cornerRadius: 20))
				.padding(.horizontal, 16)
				.padding(.bottom, bottom)
				.accessibilityHidden(message.undo == nil)
				.onTapGesture { messages.shown = nil }
				.transition(.move(edge: .bottom).combined(with: .opacity))
				.id(message.id)
				.task(id: message.id) {
					if message.stays { return }
					try? await Task.sleep(for: .seconds(message.undo == nil ? 3.6 : 8))
					if !Task.isCancelled { messages.shown = nil }
				}
			}
		}
		.animation(Sizes.easeMove(Sizes.durationSlow), value: messages.shown)
	}
}
