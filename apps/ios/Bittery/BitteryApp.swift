import SwiftUI

@main
struct BitteryApp: App {
	@UIApplicationDelegateAdaptor private var delegate: AppDelegate
	private let core: any CoreClient
	private let life: Life

	init() {
		writeBars()
		OpenedFiles.emptyAtStart()
		core = Self.core()
		life = Life(core: core)
	}

	var body: some Scene {
		WindowGroup {
			RootView(core: core, activeAccount: StoredActiveAccount(), life: life)
				.bitteryLook()
		}
	}

	private static func core() -> any CoreClient {
		#if DEBUG
		// Invented people, to look at a screen without a Server.
		if ProcessInfo.processInfo.arguments.contains("--fake-core") { return FakeCore() }
		#endif
		let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
		return NativeCoreClient {
			let keys = AppleDeviceKeys()
			let folder = try DataFolder.prepare(keys: keys)
			return try await BitteryCore.open(config: CoreConfig(dataDir: folder.path, appVersion: version, system: Self.system), keys: keys)
		}
	}

	/// What the devices of an Account say about this one. Nothing that tells it from others of its kind.
	private static var system: String {
		let version = ProcessInfo.processInfo.operatingSystemVersion
		let isPad = UIDevice.current.userInterfaceIdiom == .pad
		return "\(isPad ? "iPad" : "iPhone") OS \(version.majorVersion).\(version.minorVersion)"
	}
}

final class AppDelegate: NSObject, UIApplicationDelegate {
	/// A keyboard of somebody else would read what is typed here.
	func application(
		_ application: UIApplication, shouldAllowExtensionPointIdentifier point: UIApplication.ExtensionPointIdentifier
	) -> Bool {
		point != .keyboard
	}
}
