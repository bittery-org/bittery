import SwiftUI

/// What became of a change of the credentials.
enum CredentialOutcome {
	case changed
	/// It is made, but this Device could not open the Account with it. The page before the app comes by itself.
	case locked
	/// No answer came. The same change can be sent again to find out.
	case unknown
	case wrongPassword
	case refused(LocalizedStringResource)
}

/// A sheet with a new key, before the key counts. With the password somebody has given already.
struct NewSheet {
	let kit: EmergencyKit
	let masterPassword: String
}

/// The Account as the Server knows it, and what somebody changes about it. Its keys and passwords live in the page
/// that asks for them, and nowhere else.
@MainActor @Observable
final class AccountModel {
	/// Nothing while the Server has not said it, for example without a connection.
	private(set) var user: CurrentUserData?
	private(set) var devices: [DeviceSession]?
	private(set) var areDevicesUnknown = false
	/// The device with which something is going on.
	private(set) var busyDevice: String?
	let core: any CoreClient
	let accountId: String
	let messages: Messages

	init(core: any CoreClient, accountId: String, messages: Messages) {
		(self.core, self.accountId, self.messages) = (core, accountId, messages)
	}

	func read() async {
		if case .succeeded(.currentUser(let user)) = await core.request(.readCurrentUser(accountId: accountId)) { self.user = user }
		await readDevices()
	}

	func readDevices() async {
		if case .succeeded(.deviceSessions(let sessions)) = await core.request(.readDeviceSessions(accountId: accountId)) {
			(devices, areDevicesUnknown) = (Self.sorted(sessions), false)
		} else {
			areDevicesUnknown = devices == nil
		}
	}

	/// This one first, then what was used last.
	static func sorted(_ devices: [DeviceSession]) -> [DeviceSession] {
		devices.sorted { ($0.isCurrentSession ? 1 : 0, $0.lastActiveAt) > ($1.isCurrentSession ? 1 : 0, $1.lastActiveAt) }
	}

	/// What goes with these Vaults, also what lies in the Trash and what does not open here. Nothing when Core does not know.
	func countItems(in vaults: [VaultProjection]) async -> Int? {
		var count = 0
		for vault in vaults {
			guard case .succeeded(.vaultItemsCounted(let items, let trashed)) = await core.request(.countVaultItems(accountId: accountId, vaultId: vault.vaultId)) else { return nil }
			count += items + trashed
		}
		return count
	}

	// MARK: Credentials

	func change(_ change: CredentialChange, with masterPassword: String, refused: LocalizedStringResource) async -> CredentialOutcome {
		let request = RuntimeRequest.changeCredentials(accountId: accountId, change: change, currentMasterPassword: masterPassword)
		switch await core.request(request) {
		case .succeeded(.credentialsChanged(let isUnlocked)):
			if !isUnlocked { return .locked }
			await read()
			return .changed
		case .succeeded: return .refused(refused)
		case .failed(let error):
			switch error.code {
			case let code where code.mayHaveCounted: return .unknown
			case .credentialsRejected: return .wrongPassword
			case .rateLimited: return .refused(error.text)
			default: return .refused(error.code.said(or: refused))
			}
		}
	}

	/// The key on it does not count before the change of its kind.
	func prepareSheet(_ kind: AccountKeyKind, with masterPassword: String) async -> Result<NewSheet, CoreFailure> {
		let request = RuntimeRequest.prepareAccountKey(accountId: accountId, currentMasterPassword: masterPassword, kind: kind)
		switch await core.request(request) {
		case .succeeded(.accountKeyPrepared(_, let kit)): return .success(NewSheet(kit: kit, masterPassword: masterPassword))
		case .succeeded: return .failure(CoreFailure(code: .invariantViolation))
		case .failed(let error): return .failure(CoreFailure(code: error.code))
		}
	}

	/// Whether these are the last characters of the Secret Key.
	func checkKit(_ lastCharacters: String) async -> Result<Bool, CoreFailure> {
		switch await core.request(.checkEmergencyKit(accountId: accountId, lastCharacters: lastCharacters)) {
		case .succeeded(.emergencyKitChecked(let isRight)):
			if isRight { await read() }
			return .success(isRight)
		case .succeeded: return .failure(CoreFailure(code: .invariantViolation))
		case .failed(let error): return .failure(CoreFailure(code: error.code))
		}
	}

	// MARK: Devices

	func rename(_ device: DeviceSession, to name: String) async -> Bool {
		await about(device, .renameDeviceSession(accountId: accountId, deviceName: name, sessionId: device.id)) != nil
	}

	/// Answers whether it is signed out.
	func signOut(_ device: DeviceSession) async -> Bool {
		switch await about(device, .revokeDeviceSession(accountId: accountId, sessionId: device.id)) {
		case .currentDeviceSessionRevokeRefused?:
			messages.problem(.deviceIsThisOne)
			return false
		case nil: return false
		default: return true
		}
	}

	private func about(_ device: DeviceSession, _ request: RuntimeRequest) async -> RuntimeResponse? {
		if busyDevice != nil { return nil }
		busyDevice = device.id
		defer { busyDevice = nil }
		switch await core.request(request) {
		case .succeeded(let answer):
			await readDevices()
			return answer
		case .failed(let error):
			if error.code != .cancelled { messages.problem(error.text) }
			return nil
		}
	}
}

extension RuntimeErrorCode {
	/// Nothing has changed, and the same can be sent again.
	var isWorthAnotherTry: Bool { [.rateLimited, .connectionRequired, .retryableTransport].contains(self) }

	/// Core stopped in the middle, for example because of a Lock. The Server may have done it.
	var mayHaveCounted: Bool { [.outcomeUnknown, .runtimeClosed, .cancelled, .invariantViolation].contains(self) }

	/// Some codes only say that it did not work, and then the page knows more.
	func said(or other: LocalizedStringResource) -> LocalizedStringResource {
		switch self {
		case .authenticationUnavailable, .notApplied, .invariantViolation, .accessDenied: other
		default: text
		}
	}
}

extension DeviceSession {
	var name: String { nameOfDevice(deviceName, browser: browserName, system: osName) }

	/// "Firefox 134 auf Windows"
	var software: String {
		let browser = browserName.map { name in browserVersion?.split(separator: ".").first.map { "\(name) \($0)" } ?? name }
		if let browser, let osName { return String(localized: .deviceSoftware(browser: browser, system: osName)) }
		if let only = browser ?? osName { return only }
		return switch platform {
		case "desktop": String(localized: .deviceAppDesktop)
		case "extension": String(localized: .deviceAppExtension)
		case "ios": "iOS"
		case "android": "Android"
		default: String(localized: .deviceAppBrowser)
		}
	}
}

/// For the closed row: "iPhone 16 vor 12 Minuten und Werkstatt-PC vor 3 Tagen"
func othersInRow(_ others: [DeviceSession]) -> String {
	let words =
		others.count > 2
		? [others[0].name, String(localized: .devicesMore(count: "\(others.count - 1)"))]
		: others.map { String(localized: .deviceWhen(name: $0.name, when: ago($0.lastActiveAt))) }
	return words.formatted(.list(type: .and))
}

/// "Dezember 2025". Nobody needs to know the day.
func monthOf(_ text: String) -> String { moment(text)?.formatted(.dateTime.month(.wide).year()) ?? "" }
func isToday(_ text: String) -> Bool { moment(text).map(Calendar.current.isDateInToday) ?? false }
