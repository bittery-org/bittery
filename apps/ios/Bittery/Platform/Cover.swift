import SwiftUI
import UIKit

/// Hides what is open as soon as the app is no longer active, so the picture in the app switcher shows
/// nothing. It is a window of its own, because sheets lie above every view of the app.
@MainActor
final class Cover {
	private var window: UIWindow?
	/// A locked app has nothing to hide, and the prompt for a face would make it flicker.
	var isNeeded = false

	init() {
		let center = NotificationCenter.default
		center.addObserver(self, selector: #selector(show), name: UIScene.willDeactivateNotification, object: nil)
		center.addObserver(self, selector: #selector(hide), name: UIScene.didActivateNotification, object: nil)
	}

	@objc private func hide() { window = nil }

	@objc private func show() {
		guard isNeeded, window == nil else { return }
		let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
		guard let scene = scenes.first else { return }
		let cover = UIWindow(windowScene: scene)
		cover.windowLevel = .alert + 1
		cover.rootViewController = UIHostingController(rootView: CoverView().bitteryLook())
		cover.isHidden = false
		window = cover
	}
}

private struct CoverView: View {
	var body: some View {
		ZStack {
			OutsideGround().ignoresSafeArea()
			Wordmark()
		}
	}
}
