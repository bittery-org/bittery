import SwiftUI

/// Core with the keys and the folder of this Device. The app and the AutoFill extension each have one of their own in the
/// same folder, and neither tells the other anything.
enum CoreAtHome {
	/// `onlyAnswers` is for the extension: it uses the stored Session and never makes, renews or ends one.
	static func open(onlyAnswers: Bool = false) -> any CoreClient {
		let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
		return NativeCoreClient {
			let keys = AppleDeviceKeys()
			let folder = try DataFolder.prepare(keys: keys)
			let config = CoreConfig(dataDir: folder.path, appVersion: version, system: await Self.system, onlyAnswers: onlyAnswers)
			return try await BitteryCore.open(config: config, keys: keys)
		}
	}

	/// What the devices of an Account say about this one. Nothing that tells it from others of its kind.
	@MainActor private static var system: String {
		let version = ProcessInfo.processInfo.operatingSystemVersion
		let isPad = UIDevice.current.userInterfaceIdiom == .pad
		return "\(isPad ? "iPad" : "iPhone") OS \(version.majorVersion).\(version.minorVersion)"
	}
}
