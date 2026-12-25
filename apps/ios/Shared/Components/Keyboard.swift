import SwiftUI

extension View {
	/// Says when the keyboard comes and goes.
	func onKeyboard(_ change: @escaping (Bool) -> Void) -> some View {
		let center = NotificationCenter.default
		return onReceive(center.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in change(true) }
			.onReceive(center.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in change(false) }
	}
}
