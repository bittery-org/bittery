import LocalAuthentication
import SwiftUI

/// What the system calls it. Names of Apple are the same in every language.
enum Biometrics {
	static var name: String {
		let context = LAContext()
		_ = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
		return switch context.biometryType {
		case .touchID: "Touch ID"
		case .opticID: "Optic ID"
		default: "Face ID"
		}
	}

	static var sign: ImageResource { name == "Touch ID" ? .lucideFingerprintPattern : .lucideScanFace }
}
