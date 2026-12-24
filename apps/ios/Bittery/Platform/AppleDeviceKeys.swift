import CryptoKit
import Foundation
@preconcurrency import LocalAuthentication
import Security

/// The keys of this iPhone. One in the Keychain seals whatever the Runtime keeps secret, and one in the
/// Secure Enclave for each Account opens only after a face or a finger.
final class AppleDeviceKeys: DeviceKeys {
	/// Names what belongs to the app in the Keychain, so that a debug build keeps to itself.
	private let owner: String
	private let algorithm = SecKeyAlgorithm.eciesEncryptionCofactorX963SHA256AESGCM
	/// Asking for a key blocks its thread until the prompt is answered.
	private let prompts = DispatchQueue(label: "com.bittery.mobile.prompts", attributes: .concurrent)

	init(owner: String = Bundle.main.bundleIdentifier ?? "com.bittery.mobile") {
		self.owner = owner
	}

	// MARK: The key of the Device

	func seal(plain: Data) throws -> Data {
		guard let sealed = try AES.GCM.seal(plain, using: deviceKey(isNew: true)).combined else { throw KeyError.Failed }
		return sealed
	}

	func unseal(sealed: Data) throws -> Data {
		let key = try deviceKey(isNew: false)
		do {
			return try AES.GCM.open(AES.GCM.SealedBox(combined: sealed), using: key)
		} catch {
			throw KeyError.Invalidated
		}
	}

	private var deviceItem: [CFString: Any] {
		[
			kSecClass: kSecClassGenericPassword, kSecAttrService: owner, kSecAttrAccount: "device-key",
			kSecAttrSynchronizable: false, kSecUseDataProtectionKeychain: true,
		]
	}

	private func deviceKey(isNew mayBeNew: Bool) throws -> SymmetricKey {
		var query = deviceItem
		query[kSecReturnData] = true
		var found: CFTypeRef?
		switch SecItemCopyMatching(query as CFDictionary, &found) {
		case errSecSuccess:
			guard let bytes = found as? Data else { throw KeyError.Unavailable }
			return SymmetricKey(data: bytes)
		case errSecItemNotFound where mayBeNew:
			return try newDeviceKey()
		case errSecItemNotFound:
			throw KeyError.Invalidated
		default:
			// For example because the phone is locked.
			throw KeyError.Unavailable
		}
	}

	private func newDeviceKey() throws -> SymmetricKey {
		let key = SymmetricKey(size: .bits256)
		var item = deviceItem
		item[kSecAttrAccessible] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
		item[kSecValueData] = key.withUnsafeBytes { Data($0) }
		switch SecItemAdd(item as CFDictionary, nil) {
		case errSecSuccess: return key
		// Another thread was faster, and its key counts.
		case errSecDuplicateItem: return try deviceKey(isNew: false)
		default: throw KeyError.Unavailable
		}
	}

	// MARK: The keys behind a face or a finger

	func biometricStatus() -> BiometricStatus {
		var error: NSError?
		if LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error) { return .ready }
		return error?.code == LAError.biometryNotEnrolled.rawValue ? .notEnrolled : .unavailable
	}

	func sealForBiometrics(accountId: String, plain: Data) throws -> Data {
		// Reading the key asks nobody. Only its private half does, when it is used.
		let key = try biometricKey(accountId) ?? newBiometricKey(accountId)
		guard let open = SecKeyCopyPublicKey(key),
			let sealed = SecKeyCreateEncryptedData(open, algorithm, plain as CFData, nil)
		else { throw KeyError.Unavailable }
		return sealed as Data
	}

	func unsealWithBiometrics(accountId: String, sealed: Data, promptMessage: String) async throws -> Data {
		let context = LAContext()
		context.localizedReason = promptMessage
		// Without a title there is no second button that asks for the code of the phone.
		context.localizedFallbackTitle = ""
		return try await withTaskCancellationHandler {
			#if targetEnvironment(simulator)
			guard try biometricKey(accountId) != nil else { throw KeyError.Invalidated }
			do { try await context.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: promptMessage) }
			catch { throw Self.meaning(of: error) }
			#endif
			return try await withCheckedThrowingContinuation { answer in
				prompts.async { answer.resume(with: Result { try self.open(accountId, sealed, context) }) }
			}
		} onCancel: {
			context.invalidate()
		}
	}

	func forgetBiometrics(accountId: String) throws {
		try delete([kSecClass: kSecClassKey, kSecAttrApplicationTag: tag(accountId)])
	}

	func forgetEverything() throws {
		try delete(deviceItem)
		var query: [CFString: Any] = [
			kSecClass: kSecClassKey, kSecMatchLimit: kSecMatchLimitAll, kSecReturnAttributes: true,
			kSecUseDataProtectionKeychain: true,
		]
		query[kSecAttrKeyType] = kSecAttrKeyTypeECSECPrimeRandom
		var found: CFTypeRef?
		guard SecItemCopyMatching(query as CFDictionary, &found) == errSecSuccess else { return }
		for key in found as? [[CFString: Any]] ?? [] {
			guard let tag = key[kSecAttrApplicationTag] as? Data, tag.starts(with: Data("\(owner):".utf8)) else { continue }
			try delete([kSecClass: kSecClassKey, kSecAttrApplicationTag: tag])
		}
	}

	private func tag(_ accountId: String) -> Data { Data("\(owner):\(accountId)".utf8) }

	private func delete(_ query: [CFString: Any]) throws {
		let status = SecItemDelete(query.merging([kSecUseDataProtectionKeychain: true]) { $1 } as CFDictionary)
		guard status == errSecSuccess || status == errSecItemNotFound else { throw KeyError.Unavailable }
	}

	private func biometricKey(_ accountId: String, _ context: LAContext? = nil) throws -> SecKey? {
		var query: [CFString: Any] = [
			kSecClass: kSecClassKey, kSecAttrApplicationTag: tag(accountId), kSecReturnRef: true,
			kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom, kSecUseDataProtectionKeychain: true,
		]
		query[kSecUseAuthenticationContext] = context
		var found: CFTypeRef?
		switch SecItemCopyMatching(query as CFDictionary, &found) {
		case errSecSuccess: return (found as! SecKey)
		case errSecItemNotFound: return nil
		default: throw KeyError.Unavailable
		}
	}

	#if targetEnvironment(simulator)
	/// A simulator cannot bind a key to a face, so there the app asks for the face beside the key. An app for an
	/// iPhone does not contain this.
	private static let opensWith: SecAccessControlCreateFlags = .privateKeyUsage
	#else
	/// A new face or finger makes the key useless.
	private static let opensWith: SecAccessControlCreateFlags = [.privateKeyUsage, .biometryCurrentSet]
	#endif

	private func newBiometricKey(_ accountId: String) throws -> SecKey {
		guard let access = SecAccessControlCreateWithFlags(
			nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, Self.opensWith, nil)
		else { throw KeyError.Unavailable }
		let attributes: [CFString: Any] = [
			kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeySizeInBits: 256,
			kSecAttrTokenID: kSecAttrTokenIDSecureEnclave, kSecUseDataProtectionKeychain: true,
			kSecPrivateKeyAttrs: [
				kSecAttrIsPermanent: true, kSecAttrApplicationTag: tag(accountId), kSecAttrAccessControl: access,
			] as [CFString: Any],
		]
		guard let key = SecKeyCreateRandomKey(attributes as CFDictionary, nil) else { throw KeyError.Unavailable }
		return key
	}

	private func open(_ accountId: String, _ sealed: Data, _ context: LAContext) throws -> Data {
		guard let key = try biometricKey(accountId, context) else { throw KeyError.Invalidated }
		var error: Unmanaged<CFError>?
		if let plain = SecKeyCreateDecryptedData(key, algorithm, sealed as CFData, &error) { return plain as Data }
		throw Self.meaning(of: error?.takeRetainedValue())
	}

	static func meaning(of error: (any Error)?) -> KeyError {
		guard let error = error as NSError? else { return .Failed }
		if error.domain == LAError.errorDomain, let code = LAError.Code(rawValue: error.code) {
			switch code {
			case .userCancel, .appCancel, .systemCancel, .userFallback: return .Cancelled
			case .biometryLockout: return .LockedOut
			case .biometryNotAvailable, .passcodeNotSet: return .Unavailable
			case .biometryNotEnrolled: return .Invalidated
			default: return .Failed
			}
		}
		// After a new face or finger the key is still listed, but nothing opens with it any more.
		return error.domain == NSOSStatusErrorDomain && error.code == Int(errSecItemNotFound) ? .Invalidated : .Failed
	}
}
