import Foundation

/// What the app and the AutoFill extension have together. A debug build keeps to itself.
enum Home {
	/// The app itself, in both of them.
	static let id = Bundle.main.object(forInfoDictionaryKey: "BitteryID") as? String ?? "com.bittery.mobile"
	/// The Keychain has a group for them too. It is the only one in the entitlements, so every new item lands in it and
	/// nobody has to name the prefix of whoever signed.
	private static var group: String { "group.\(id)" }
	static var folder: URL? { FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group) }

	/// Only an ID of an Account lies here, and what somebody chose for the extension.
	nonisolated(unsafe) static let settings = UserDefaults(suiteName: group) ?? .standard

	/// Whether iOS may know the websites and user names. Nothing until somebody has answered.
	static var suggests: Bool? {
		get { settings.object(forKey: "suggests") as? Bool }
		set { settings.set(newValue, forKey: "suggests") }
	}
}
