import AuthenticationServices

extension Asked {
	init(passwordsFor services: [ASCredentialServiceIdentifier]) { self = .password(websites: services.websites) }
	init(codesFor services: [ASCredentialServiceIdentifier]) { self = .code(websites: services.websites) }

	init(_ parameters: ASPasskeyCredentialRequestParameters, services: [ASCredentialServiceIdentifier]) {
		let passkey = PasskeyAsked(
			rpId: parameters.relyingPartyIdentifier, clientDataHash: parameters.clientDataHash, allowed: parameters.allowedCredentials,
			needsPerson: parameters.userVerificationPreference.needsPerson)
		self = .passkey(passkey, websites: services.websites)
	}

	/// The answer to one suggestion above the keyboard.
	init?(_ request: any ASCredentialRequest) {
		switch request {
		case let request as ASPasskeyCredentialRequest:
			guard let identity = request.credentialIdentity as? ASPasskeyCredentialIdentity else { return nil }
			let passkey = PasskeyAsked(
				rpId: identity.relyingPartyIdentifier, clientDataHash: request.clientDataHash, allowed: [identity.credentialID],
				needsPerson: request.userVerificationPreference.needsPerson)
			self = .passkey(passkey, websites: [])
		case let request as ASPasswordCredentialRequest: self = .password(websites: [request.credentialIdentity.serviceIdentifier].compactMap(\.website))
		case let request as ASOneTimeCodeCredentialRequest: self = .code(websites: [request.credentialIdentity.serviceIdentifier].compactMap(\.website))
		default: return nil
		}
	}

	/// Core makes keys for ES256 and nothing else.
	init?(new request: any ASCredentialRequest) {
		guard let request = request as? ASPasskeyCredentialRequest, let identity = request.credentialIdentity as? ASPasskeyCredentialIdentity,
			request.supportedAlgorithms.isEmpty || request.supportedAlgorithms.contains(.ES256)
		else { return nil }
		self = .newPasskey(
			NewPasskeyAsked(
				rpId: identity.relyingPartyIdentifier, clientDataHash: request.clientDataHash, userName: identity.userName, userId: identity.userHandle,
				excluded: request.excludedCredentials?.map(\.credentialID) ?? [], needsPerson: request.userVerificationPreference.needsPerson))
	}
}

extension [ASCredentialServiceIdentifier] {
	/// A page that an app shows is not the app. If iOS names the page, what belongs to the app does not fit there.
	fileprivate var websites: [String] {
		let pages = filter { $0.type == .URL }
		return (pages.isEmpty ? self : pages).compactMap(\.website)
	}
}

extension ASCredentialServiceIdentifier {
	/// An address, as Core compares it. A domain has none of its own. For a list iOS names one only for an encrypted page
	/// or app. For a suggestion above the keyboard it always does, so nobody can say there that a page has no encryption.
	fileprivate var website: String? {
		switch type {
		case .domain: "https://\(identifier)"
		case .URL: withPort
		default: nil
		}
	}

	/// iOS leaves out only the usual port of an address. To Core one without a port says that nobody knows it.
	private var withPort: String {
		guard var url = URLComponents(string: identifier), let scheme = url.scheme, url.port == nil else { return identifier }
		url.port = ["http": 80, "https": 443][scheme]
		return url.string ?? identifier
	}
}

extension ASAuthorizationPublicKeyCredentialUserVerificationPreference {
	/// "Preferred" is not enough to ask somebody twice.
	fileprivate var needsPerson: Bool { self == .required }
}
