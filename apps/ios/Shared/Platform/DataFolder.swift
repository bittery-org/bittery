import Foundation

/// Where everything of the Runtime lies: in no backup, and unreadable while the phone is locked.
enum DataFolder {
	/// The app and its AutoFill extension both open it.
	private static var url: URL {
		(Home.folder ?? URL.applicationSupportDirectory).appending(path: "Bittery", directoryHint: .isDirectory)
	}

	static func prepare(keys: AppleDeviceKeys) throws -> URL {
		var url = url
		// The Keychain outlives an app that was deleted. What it kept belongs to nobody any more.
		if !FileManager.default.fileExists(atPath: url.path) { try keys.forgetEverything() }
		try FileManager.default.createDirectory(
			at: url, withIntermediateDirectories: true, attributes: [.protectionKey: FileProtectionType.complete])
		var values = URLResourceValues()
		values.isExcludedFromBackup = true
		try url.setResourceValues(values)
		return url
	}
}
