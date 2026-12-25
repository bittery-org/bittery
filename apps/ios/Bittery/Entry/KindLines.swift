import SwiftUI

/// What an Item of this kind has, in the order in which somebody needs it.
struct KindLines: View {
	let model: EntryModel

	var body: some View {
		switch model.draft.category {
		case .login: LoginLines(model: model)
		case .creditCard: CardLines(model: model)
		case .secureNote: TextLine(model: model, name: .note, label: .formText, isLong: true)
		case .identity: IdentityLines(model: model)
		case .authenticator: AuthenticatorLines(model: model)
		}
	}
}

private struct LoginLines: View {
	let model: EntryModel
	@Environment(\.look) private var look

	var body: some View {
		TextLine(model: model, name: .website, label: .itemValueWebsite, placeholder: "netflix.com").addressKeyboard(.URL)
		ForEach(model.draft.websites) { website in
			if model.draft.removed.contains(website.id) {
				GoneLine(label: .formAnotherWebsite) { model.bringBack(website.id) }
			} else {
				EntryLine(label: .formAnotherWebsite, onRemove: { model.remove(website, from: \.websites, isEmpty: website.url.isEmpty) }) {
					WritingField(text: url(of: website), label: .formAnotherWebsite, takesFocus: model.fresh == website.id)
				}
				.addressKeyboard(.URL)
			}
		}
		VStack(alignment: .leading, spacing: 0) {
			TextLine(model: model, name: .username, label: .itemStepUsername, placeholder: model.isNew ? .formOrEmail : nil)
				.addressKeyboard(.emailAddress)
			if model.isNew, !model.usernames.isEmpty {
				HStack(spacing: 16) {
					ForEach(model.usernames, id: \.self) { address in
						QuietLink("\(address)") { model.write(.username, address) }
							.accessibilityAddTraits(model.draft[.username] == address ? .isSelected : [])
					}
				}
				.padding(.horizontal, 16)
			}
		}
		PasswordLine(model: model)
		// A website may know one no longer. Then it can go without the rest of the login.
		ForEach(model.draft.passkeys, id: \.credentialId) { passkey in
			if model.draft.removed.contains(passkey.credentialId) {
				GoneLine(label: .itemValuePasskey) { model.bringBack(passkey.credentialId) }
			} else {
				EntryLine(label: .itemValuePasskey, onRemove: { model.remove(passkey) }) {
					ViewThatFits(in: .horizontal) {
						HStack(alignment: .firstTextBaseline, spacing: 8) { words(of: passkey) }
						VStack(alignment: .leading, spacing: 0) { words(of: passkey) }
					}
					.frame(minHeight: 28)
					.accessibilityElement(children: .combine)
				}
			}
		}
		CodeKeyLine(model: model, isOptional: true)
		if model.draft.hasStoredKey || !model.draft[.codeKey].isEmpty { CodeKindLine(model: model) }
	}

	@ViewBuilder private func words(of passkey: PublicPasskey) -> some View {
		Text(verbatim: passkey.rpName.isEmpty ? passkey.rpId : passkey.rpName).writing(.row)
		Text(verbatim: passkey.userName).writing(.small).foregroundStyle(look.inkQuiet)
	}

	private func url(of website: Website) -> Binding<String> {
		Binding {
			model.draft.websites.first { $0.id == website.id }?.url ?? ""
		} set: { url in
			model.change { draft in
				if let index = draft.websites.firstIndex(where: { $0.id == website.id }) { draft.websites[index].url = url }
			}
		}
	}
}

private struct CardLines: View {
	let model: EntryModel

	var body: some View {
		TextLine(model: model, name: .cardNumber, label: .itemStepNumber, isMono: true, format: { text, _ in shownCardNumber(text) })
			.keyboardType(.numberPad)
		HStack(alignment: .top, spacing: 10) {
			TextLine(
				model: model, name: .expiryDate, label: .itemStepExpiry, placeholder: .formExpiryAsk, isMono: true,
				format: { shownExpiry($0, after: $1) })
			TextLine(model: model, name: .cvv, label: .itemStepCvv, isSecret: !model.isNew, isMono: true, format: { text, _ in digits(text, 4) })
		}
		.keyboardType(.numberPad)
		TextLine(model: model, name: .pin, label: .itemValuePin, isSecret: !model.isNew, isMono: true, format: { text, _ in digits(text, 12) })
			.keyboardType(.numberPad)
		TextLine(model: model, name: .holder, label: .formHolder).textInputAutocapitalization(.words).autocorrectionDisabled()
		TextLine(model: model, name: .billingAddress, label: .itemValueBillingAddress, isOptional: true, isLong: true)
	}

	private func digits(_ text: String, _ most: Int) -> String { String(text.filter { $0.isASCII && $0.isNumber }.prefix(most)) }
}

private struct IdentityLines: View {
	let model: EntryModel

	var body: some View {
		Group {
			TextLine(model: model, name: .firstName, label: .formFirstName)
			TextLine(model: model, name: .middleName, label: .formMiddleName, isOptional: true)
			TextLine(model: model, name: .lastName, label: .formLastName)
		}
		.textInputAutocapitalization(.words)
		.autocorrectionDisabled()
		ForEach(model.draft.addresses) { address in
			let isFirst = address.id == model.draft.addresses.first?.id
			let label: LocalizedStringResource = isFirst ? .itemStepPostalAddress : .itemValueAnotherAddress
			if model.draft.removed.contains(address.id) {
				GoneLine(label: label) { model.bringBack(address.id) }
			} else {
				EntryLine(label: label, onRemove: isFirst ? nil : { model.remove(address, from: \.addresses, isEmpty: address.lines.isEmpty) }) {
					AddressField(address: part(address, of: \.addresses), takesFocus: model.fresh == address.id)
				}
			}
		}
		TextLine(
			model: model, name: .dateOfBirth, label: .itemValueBirthday, placeholder: .formBirthdayAsk, isOptional: true,
			format: { Birthday.grouped($0, after: $1) }
		)
		.keyboardType(.numbersAndPunctuation)
		ForEach(model.draft.phones) { phone in
			if model.draft.removed.contains(phone.id) {
				GoneLine(label: .itemValuePhone) { model.bringBack(phone.id) }
			} else {
				PhoneLine(phone: part(phone, of: \.phones), takesFocus: model.fresh == phone.id) {
					model.remove(phone, from: \.phones, isEmpty: phone.number.isEmpty)
				}
			}
		}
		TextLine(model: model, name: .email, label: .itemValueEmail, isOptional: true).addressKeyboard(.emailAddress)
		TextLine(model: model, name: .identityCard, label: .itemValueIdCard, isOptional: true, isSecret: !model.isNew)
		TextLine(model: model, name: .passport, label: .itemValuePassport, isOptional: true, isSecret: !model.isNew)
		TextLine(model: model, name: .license, label: .itemValueLicense, isOptional: true, isSecret: !model.isNew)
		TextLine(model: model, name: .ssn, label: .itemValueSsn, isOptional: true, isSecret: !model.isNew)
	}

	private func part<Entry: Identifiable>(_ entry: Entry, of list: WritableKeyPath<EntryDraft, [Entry]>) -> Binding<Entry>
	where Entry.ID == String {
		Binding {
			model.draft[keyPath: list].first { $0.id == entry.id } ?? entry
		} set: { changed in
			model.change { draft in
				if let index = draft[keyPath: list].firstIndex(where: { $0.id == entry.id }) { draft[keyPath: list][index] = changed }
			}
		}
	}
}

private struct AddressField: View {
	@Binding var address: Address
	let takesFocus: Bool
	@Environment(\.look) private var look

	var body: some View {
		VStack(spacing: 6) {
			WritingField(text: $address.street, label: .formStreet, placeholder: .formStreet, takesFocus: takesFocus)
			look.line.frame(height: 1)
			HStack(spacing: 12) {
				WritingField(text: $address.zip, label: .formZip, placeholder: .formZip).frame(maxWidth: 96)
				WritingField(text: $address.city, label: .formCity, placeholder: .formCity)
			}
			look.line.frame(height: 1)
			if !address.state.isEmpty {
				WritingField(text: $address.state, label: .formState, placeholder: .formState)
				look.line.frame(height: 1)
			}
			WritingField(text: $address.country, label: .formCountry, placeholder: .formCountry)
		}
		.textInputAutocapitalization(.words)
		.padding(.vertical, 4)
	}
}

private struct PhoneLine: View {
	@Binding var phone: PhoneNumber
	let takesFocus: Bool
	let onRemove: () -> Void
	@Environment(\.look) private var look

	var body: some View {
		EntryLine(label: .itemValuePhone, onRemove: onRemove) {
			HStack(spacing: 8) {
				WritingField(text: $phone.number, label: .itemValuePhone, takesFocus: takesFocus).keyboardType(.phonePad)
				Menu {
					Picker(selection: $phone.label) {
						ForEach(kinds, id: \.self) { Text(verbatim: PhoneNumber(id: "", label: $0, number: "").word).tag($0) }
					} label: { Text(.itemValuePhone) }
				} label: {
					HStack(spacing: 6) {
						Text(verbatim: phone.word).writing(.small)
						Sign(.lucideChevronDown, size: 14)
					}
					.foregroundStyle(look.inkSoft)
					.frame(minHeight: 32)
					.contentShape(.rect)
				}
				.accessibilityLabel(Text(.formPhoneKind(kind: phone.word)))
			}
		}
	}

	private var kinds: [String] {
		let known = ["Mobile", "Home", "Work", "Other"]
		return known.contains(phone.label) ? known : [phone.label] + known
	}
}

private struct AuthenticatorLines: View {
	let model: EntryModel

	var body: some View {
		CodeKeyLine(model: model, isOptional: false)
		TextLine(model: model, name: .codeAccount, label: .itemValueAccount, placeholder: .formOrEmail).addressKeyboard(.emailAddress)
		TextLine(model: model, name: .codeIssuer, label: .itemValueIssuer, isOptional: true)
		CodeKindLine(model: model)
	}
}

/// The key for one-time codes. A link for an authenticator can be pasted here too, and fills in all it knows.
private struct CodeKeyLine: View {
	let model: EntryModel
	let isOptional: Bool

	var body: some View {
		TextLine(
			model: model, name: .codeKey, label: isOptional ? .formCodeKey : .formKey,
			// One that is there is a secret, and nobody has to see it to keep it.
			placeholder: model.draft.hasStoredKey ? "••••••••" : nil, hint: model.draft.hasStoredKey ? nil : .formKeyHint,
			isOptional: isOptional, isMono: true
		)
		.keyboardType(.asciiCapable)
		.textInputAutocapitalization(.characters)
		.autocorrectionDisabled()
	}
}

/// For the few services whose codes are not like all the others.
private struct CodeKindLine: View {
	let model: EntryModel
	@Environment(\.look) private var look

	var body: some View {
		if model.draft.lines.contains(.codeKind) {
			let code = model.draft.code
			EntryLine(label: .formCodeKind, onRemove: { model.remove(.codeKind) }) {
				VStack(alignment: .leading, spacing: 8) {
					Segmented(
						label: .formCodeDigitsLabel, value: code.digits, options: [6, 7, 8].map { ($0, .formCodeDigits(count: "\($0)")) }
					) { digits in model.change { $0.code.digits = digits } }
					Segmented(
						label: .formCodeAlgorithm, value: code.algorithm,
						options: [TotpAlgorithm.sha1, .sha256, .sha512].map { ($0, "\($0.rawValue)") }
					) { algorithm in model.change { $0.code.algorithm = algorithm } }
					Stepper(value: Binding { code.period } set: { period in model.change { $0.code.period = period } }, in: 15...120, step: 15) {
						Text(.formCodePeriod).writing(.small).foregroundStyle(look.inkSoft)
						Text(verbatim: "\(code.period)").writing(.row.tabular)
					}
				}
				.padding(.vertical, 6)
			}
		}
	}
}

extension View {
	fileprivate func addressKeyboard(_ kind: UIKeyboardType) -> some View {
		keyboardType(kind).textInputAutocapitalization(.never).autocorrectionDisabled()
	}
}

extension Address {
	static var empty: Address { Address(city: "", country: "", id: UUID().uuidString, state: "", street: "", zip: "") }
}

extension PhoneNumber {
	static var empty: PhoneNumber { PhoneNumber(id: UUID().uuidString, label: "Mobile", number: "") }
}

extension Address: Identifiable {}
extension PhoneNumber: Identifiable {}
extension CustomField: Identifiable {}
