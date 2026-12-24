import SwiftUI
import UIKit

extension View {
	/// The app draws its own bars. iOS stops swiping back together with its bar, so this keeps the finger.
	func hiddenBar(canGoBack: Bool) -> some View {
		toolbar(.hidden, for: .navigationBar).background { SwipeBack(isOn: canGoBack) }
	}
}

private struct SwipeBack: UIViewControllerRepresentable {
	let isOn: Bool

	func makeUIViewController(context: Context) -> Controller { Controller() }

	func updateUIViewController(_ controller: Controller, context: Context) { controller.isOn = isOn }

	final class Controller: UIViewController, UIGestureRecognizerDelegate {
		var isOn = true

		override func viewDidAppear(_ animated: Bool) {
			super.viewDidAppear(animated)
			navigationController?.interactivePopGestureRecognizer?.delegate = self
		}

		func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
			isOn && (navigationController?.viewControllers.count ?? 0) > 1
		}
	}
}
