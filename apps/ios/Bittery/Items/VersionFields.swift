import Foundation

/// One thing that two versions of an Item say differently.
struct DifferingField: Identifiable, Equatable {
	let id: String
	let label: String
	let own: String
	let theirs: String
	let isSecret: Bool
}

extension ItemProjection {
	/// Only what differs is a question. A field that this app does not know is named, but not shown.
	var differingFields: [DifferingField] {
		guard let ownVersion else { return [] }
		let (own, theirs) = (Self.said(ownVersion.data, ownVersion.hasTotp), Self.said(data, hasTotp))
		let order = own.map(\.name)
		let place = { (name: String) in order.firstIndex(of: name) ?? order.count }
		return ownVersion.differs.sorted { place($0) < place($1) }.map { name in
			let (mine, other) = (own.first { $0.name == name }, theirs.first { $0.name == name })
			let nothing = String(localized: .versionNothing)
			let (one, another) = (mine?.text ?? nothing, other?.text ?? nothing)
			// The key of the codes is in no list, so nobody can see how the two differ.
			let isUnseen = one == another
			return DifferingField(
				id: name, label: (mine ?? other).map { String(localized: $0.label) } ?? name,
				own: isUnseen ? String(localized: .versionOwnDiffers) : one,
				theirs: isUnseen ? String(localized: .versionTheirsDiffers) : another,
				isSecret: !isUnseen && (mine ?? other)?.isSecret == true)
		}
	}

	private struct Said {
		let name: String
		let label: LocalizedStringResource
		let text: String?
		var isSecret = false

		init(_ name: String, _ label: LocalizedStringResource, _ text: String?, isSecret: Bool = false) {
			(self.name, self.label, self.isSecret) = (name, label, isSecret)
			self.text = text.flatMap { $0.isEmpty ? nil : $0 }
		}
	}

	/// By the names that Core gives, in the order of an open Item.
	private static func said(_ data: PublicItemDraft, _ hasTotp: Bool) -> [Said] {
		let ofKind: [Said]
		let fields: [CustomField]
		switch data {
		case .login(let data):
			fields = data.customFields
			ofKind = [
				Said("username", .itemStepUsername, data.username), Said("password", .itemStepPassword, data.password, isSecret: true),
				Said("url", .itemValueWebsite, data.url), Said("urls", .itemValueWebsites, data.urls.joined(separator: "\n")),
				Said("note", .itemValueNote, data.note, isSecret: true),
			] + codes(hasTotp, data.totpAccountName, data.totpIssuer, data.totpDigits, data.totpAlgorithm, data.totpPeriod)
		case .secureNote(let data):
			fields = data.customFields
			ofKind = [Said("note", .itemValueNote, data.note, isSecret: true)]
		case .creditCard(let data):
			fields = data.customFields
			ofKind = [
				Said("cardNumber", .itemStepNumber, data.cardNumber, isSecret: true), Said("expiryDate", .itemStepExpiry, data.expiryDate),
				Said("cvv", .itemStepCvv, data.cvv, isSecret: true), Said("pin", .itemValuePin, data.pin, isSecret: true),
				Said("cardholderName", .itemValueHolder, data.cardholderName),
				Said("billingAddress", .itemValueBillingAddress, data.billingAddress),
			]
		case .identity(let data):
			fields = data.customFields
			ofKind = [
				Said("firstName", .formFirstName, data.firstName), Said("middleName", .formMiddleName, data.middleName),
				Said("lastName", .formLastName, data.lastName), Said("dateOfBirth", .itemValueBirthday, data.dateOfBirth.map(birthday)),
				Said("email", .itemValueEmail, data.email),
				Said("phoneNumbers", .itemValuePhone, data.phoneNumbers.map { "\($0.word): \($0.number)" }.joined(separator: "\n")),
				Said("addresses", .itemStepPostalAddress, data.addresses.map { $0.lines.joined(separator: "\n") }.joined(separator: "\n\n")),
				Said("ssn", .itemValueSsn, data.ssn, isSecret: true),
				Said("identityCardNumber", .itemValueIdCard, data.identityCardNumber, isSecret: true),
				Said("passportNumber", .itemValuePassport, data.passportNumber, isSecret: true),
				Said("driversLicense", .itemValueLicense, data.driversLicense, isSecret: true),
			]
		case .authenticator(let data):
			fields = data.customFields
			ofKind = codes(hasTotp, data.totpAccountName, data.totpIssuer, data.totpDigits, data.totpAlgorithm, data.totpPeriod)
		}
		return [Said("title", .itemValueEntryName, data.title)] + ofKind + [
			Said("notes", .itemValueNote, data.notes, isSecret: true),
			Said("customFields", .versionOwnFields, fields.map { "\($0.label): \($0.value)" }.joined(separator: "\n"), isSecret: true),
			Said("tags", .tags, data.tags.joined(separator: ", ")),
		]
	}

	private static func codes(
		_ hasKey: Bool, _ account: String?, _ issuer: String?, _ digits: Int?, _ algorithm: TotpAlgorithm?, _ period: Int?
	) -> [Said] {
		[
			Said("totpSecret", .formCodeKey, hasKey ? String(localized: .versionHasKey) : nil),
			Said("totpAccountName", .itemValueAccount, account), Said("totpIssuer", .itemValueIssuer, issuer),
			Said("totpDigits", .formCodeDigitsLabel, digits.map { "\($0)" }),
			Said("totpAlgorithm", .formCodeAlgorithm, algorithm?.rawValue), Said("totpPeriod", .formCodePeriod, period.map { "\($0)" }),
		]
	}
}
