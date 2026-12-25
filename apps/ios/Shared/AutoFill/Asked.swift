import Foundation

/// What iOS asks for. It says which website this is about, and has checked that itself. Nothing here comes from the app
/// that shows the field.
enum Asked: Equatable {
	/// The websites of the page or app. An app that has proved none comes without any.
	case password(websites: [String])
	case code(websites: [String])
	/// A website that takes a passkey. Many of them take a password too.
	case passkey(PasskeyAsked, websites: [String])
	case newPasskey(NewPasskeyAsked)
}

struct PasskeyAsked: Equatable {
	let rpId: String
	let clientDataHash: Data
	/// Without any, every passkey of the website fits.
	let allowed: [Data]
	let needsPerson: Bool
}

struct NewPasskeyAsked: Equatable {
	let rpId: String
	let clientDataHash: Data
	let userName: String
	let userId: Data
	let excluded: [Data]
	let needsPerson: Bool
}

/// The Item behind a suggestion of iOS. The name means nothing outside of Bittery.
struct Suggested: Equatable {
	let accountId: String
	let itemId: String

	init(accountId: String, itemId: String) { (self.accountId, self.itemId) = (accountId, itemId) }

	init?(record: String?) {
		let parts = (record ?? "").split(separator: "/").map(String.init)
		guard parts.count == 2 else { return nil }
		self.init(accountId: parts[0], itemId: parts[1])
	}

	var record: String { "\(accountId)/\(itemId)" }
}

/// What iOS gets, and nothing beside it.
enum Answer: Equatable {
	case password(userName: String, password: String)
	case code(String)
	case signedIn(PasskeyAnswer)
	case created(NewPasskeyAnswer)
	/// One of the passkeys that the website already knows is here.
	case exists
	case cancelled
}

struct PasskeyAnswer: Equatable { let credentialId, userHandle, authenticatorData, signature: Data }
struct NewPasskeyAnswer: Equatable { let credentialId, attestationObject: Data }
