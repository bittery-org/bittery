import SwiftUI
import UIKit

/// Leaving and coming back. As soon as the app is no longer active a cover hides what is open, so the picture in
/// the app switcher shows nothing. It stays until Core has said what may still be seen.
@MainActor
final class Life {
	/// A locked app has nothing to hide, and the prompt for a face would make it flicker.
	var hasContent = false
	/// Everything has to be asked for anew.
	var onStale: () -> Void = {}
	/// Each keeps what somebody is writing. That comes first, because Core may lock once somebody has left.
	var writers: [UUID: () async -> Void] = [:]
	private let core: any CoreClient
	private let cover = Cover()
	/// One after the other, however fast somebody goes and comes back.
	private var turn: Task<Void, Never>?
	private var isAsleep = false
	private var isActive = true
	/// How often somebody has left.
	private var departures = 0
	var isCovered: Bool { cover.isShown }

	init(core: any CoreClient, center: NotificationCenter = .default) {
		self.core = core
		center.addObserver(self, selector: #selector(leaves), name: UIScene.willDeactivateNotification, object: nil)
		center.addObserver(self, selector: #selector(sleeps), name: UIScene.didEnterBackgroundNotification, object: nil)
		center.addObserver(self, selector: #selector(wakes), name: UIScene.willEnterForegroundNotification, object: nil)
		center.addObserver(self, selector: #selector(isBack), name: UIScene.didActivateNotification, object: nil)
	}

	@objc private func leaves() {
		isActive = false
		if hasContent { cover.show() }
	}

	@objc private func isBack() {
		isActive = true
		if !isAsleep { cover.hide() }
	}

	@objc private func sleeps() {
		isAsleep = true
		departures += 1
		// iOS gives a few seconds, and letting go of a file takes none of them.
		let time = UIApplication.shared.beginBackgroundTask()
		next { [core, writers] in
			for keep in writers.values { await keep() }
			// A face, the camera, a file to choose and the sheet for sharing all leave the app in front on iOS.
			_ = await core.request(.appLeft(awaitsAnswer: false))
			await core.sleep()
			UIApplication.shared.endBackgroundTask(time)
		}
	}

	@objc private func wakes() {
		guard isAsleep else { return }
		let visit = departures
		next { [self] in
			let counts = await core.wake()
			if counts {
				_ = await core.request(.recheckDevice)
				_ = await core.request(.networkReturned)
			} else {
				onStale()
			}
			// Somebody has left again meanwhile, and the next visit needs a look of its own.
			if visit != departures { return }
			isAsleep = false
			if isActive { cover.hide() }
		}
	}

	private func next(_ action: @escaping @MainActor () async -> Void) {
		let before = turn
		turn = Task {
			await before?.value
			await action()
		}
	}
}

extension EnvironmentValues {
	@Entry var life: Life?
}

/// A window of its own, because sheets lie above every view of the app.
@MainActor
private final class Cover {
	private var window: UIWindow?
	var isShown: Bool { window != nil }

	func show() {
		let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
		guard window == nil, let scene = scenes.first else { return }
		let cover = UIWindow(windowScene: scene)
		cover.windowLevel = .alert + 1
		cover.rootViewController = UIHostingController(rootView: CoverView().bitteryLook())
		cover.isHidden = false
		window = cover
	}

	func hide() { window = nil }
}

private struct CoverView: View {
	var body: some View {
		ZStack {
			OutsideGround().ignoresSafeArea()
			Wordmark()
		}
	}
}
