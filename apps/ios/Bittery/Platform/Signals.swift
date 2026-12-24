import Network
import SwiftUI
import UIKit

/// What Core cannot see on an iPhone: that somebody touches the screen, and that the network is back.
struct Signals: ViewModifier {
	let core: any CoreClient
	let accounts: [AccountStatus]

	func body(content: Content) -> some View {
		content
			.background { TouchWatcher(onTouch: noteActivity) }
			.task { await followNetwork() }
	}

	private func noteActivity() {
		for account in accounts where account.access == .unlocked {
			Task { await core.request(.recordActivity(accountId: account.accountId, kind: .interaction)) }
		}
	}

	private func followNetwork() async {
		var wasThere = true
		for await path in NWPathMonitor() {
			let isThere = path.status == .satisfied
			if isThere, !wasThere { _ = await core.request(.networkReturned) }
			wasThere = isThere
		}
	}
}

/// Sees every touch of the window and never takes one.
private struct TouchWatcher: UIViewRepresentable {
	let onTouch: () -> Void

	func makeUIView(context: Context) -> Watcher { Watcher() }

	func updateUIView(_ view: Watcher, context: Context) { view.gesture.onTouch = onTouch }

	final class Watcher: UIView {
		let gesture = Touches()

		override func willMove(toWindow window: UIWindow?) {
			self.window?.removeGestureRecognizer(gesture)
			window?.addGestureRecognizer(gesture)
		}
	}

	final class Touches: UIGestureRecognizer, UIGestureRecognizerDelegate {
		var onTouch: () -> Void = {}
		private var last: ContinuousClock.Instant?

		init() {
			super.init(target: nil, action: nil)
			delegate = self
			(cancelsTouchesInView, delaysTouchesEnded) = (false, false)
		}

		override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
			state = .failed
			// Core counts in minutes.
			if let last, last.duration(to: .now) < .seconds(10) { return }
			last = .now
			onTouch()
		}

		func gestureRecognizer(_: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith _: UIGestureRecognizer) -> Bool { true }
	}
}
