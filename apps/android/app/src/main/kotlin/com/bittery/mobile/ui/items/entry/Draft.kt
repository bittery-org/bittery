package com.bittery.mobile.ui.items.entry

import com.bittery.mobile.core.protocol.Address
import com.bittery.mobile.core.protocol.AuthenticatorItemData
import com.bittery.mobile.core.protocol.CreditCardItemData
import com.bittery.mobile.core.protocol.CustomField
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.EditableItemDraft
import com.bittery.mobile.core.protocol.EditableLoginItemData
import com.bittery.mobile.core.protocol.IdentityItemData
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.PhoneNumber
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.SecureNoteItemData
import com.bittery.mobile.core.protocol.TotpAlgorithm

/** An Item without anything in it. */
fun nothingOf(kind: ItemCategory): EditableItemDraft =
	when (kind) {
		ItemCategory.Login -> EditableItemDraft.Login(EditableLoginItemData(title = ""))
		ItemCategory.SecureNote -> EditableItemDraft.SecureNote(SecureNoteItemData(note = "", title = ""))
		ItemCategory.CreditCard -> EditableItemDraft.CreditCard(CreditCardItemData(title = ""))
		ItemCategory.Identity -> EditableItemDraft.Identity(IdentityItemData(title = ""))
		ItemCategory.Authenticator -> EditableItemDraft.Authenticator(AuthenticatorItemData(title = "", totpSecret = ""))
	}

/** Core keeps Passkeys with the Item by itself. [codeKey] is no part of what a page gets. */
fun PublicItemDraft.editable(codeKey: String?): EditableItemDraft =
	when (this) {
		is PublicItemDraft.Login ->
			with(data) {
				EditableItemDraft.Login(
					EditableLoginItemData(
						customFields = customFields,
						note = note,
						notes = notes,
						password = password,
						// Core adds the one that is replaced, and without these the others would be gone.
						passwordHistory = passwordHistory,
						tags = tags,
						title = title,
						totpAccountName = totpAccountName,
						totpAlgorithm = totpAlgorithm,
						totpDigits = totpDigits,
						totpIssuer = totpIssuer,
						totpPeriod = totpPeriod,
						totpSecret = codeKey,
						url = url,
						urls = urls,
						username = username,
					),
				)
			}
		is PublicItemDraft.SecureNote -> EditableItemDraft.SecureNote(data)
		is PublicItemDraft.CreditCard -> EditableItemDraft.CreditCard(data)
		is PublicItemDraft.Identity -> EditableItemDraft.Identity(data)
		is PublicItemDraft.Authenticator -> EditableItemDraft.Authenticator(data.copy(totpSecret = codeKey.orEmpty()))
	}

val EditableItemDraft.kind
	get() =
		when (this) {
			is EditableItemDraft.Login -> ItemCategory.Login
			is EditableItemDraft.SecureNote -> ItemCategory.SecureNote
			is EditableItemDraft.CreditCard -> ItemCategory.CreditCard
			is EditableItemDraft.Identity -> ItemCategory.Identity
			is EditableItemDraft.Authenticator -> ItemCategory.Authenticator
		}

/** Opens [draft] in the form. What nobody touches comes out of it as it went in. */
fun EntryForm.fill(draft: EditableItemDraft, dates: DateWriting) {
	fun write(line: Line, stored: String?, isOptional: Boolean = false, shown: (String) -> String = { it }) {
		if (stored.isNullOrEmpty()) return
		show(line, stored, shown(stored))
		if (isOptional) lines += line
	}
	fun writeCode(title: String, account: String?, issuer: String?, settings: CodeSettings) {
		write(Line.CodeAccount, account)
		// Mostly the service is the name of the Item, and nobody has to read it twice.
		write(Line.CodeIssuer, issuer, isOptional = issuer != title)
		code = settings
		if (settings != CodeSettings()) lines += Line.CodeSettings
	}
	fun writeAll(title: String, note: String?, own: List<CustomField>, tags: List<String>) {
		write(Line.Title, title)
		write(Line.Note, note, isOptional = true)
		for (field in own) fields += OwnField(field.type, field.id, field.label, field.value)
		setTags(tags)
	}
	when (draft) {
		is EditableItemDraft.Login ->
			with(draft.data) {
				writeAll(title, notes, customFields, tags)
				write(Line.Website, url, shown = ::shortWebsite)
				for (url in urls) websites += AnotherWebsite(url, shortWebsite(url))
				write(Line.Username, username)
				write(Line.Password, password)
				write(Line.CodeKey, totpSecret, isOptional = true)
				writeCode(title, totpAccountName, totpIssuer, settingsOf(totpAlgorithm, totpDigits, totpPeriod))
			}
		is EditableItemDraft.SecureNote ->
			with(draft.data) {
				writeAll(title, null, customFields, tags)
				write(Line.Text, note)
			}
		is EditableItemDraft.CreditCard ->
			with(draft.data) {
				writeAll(title, notes, customFields, tags)
				write(Line.CardNumber, cardNumber)
				write(Line.CardExpiry, expiryDate, shown = ::digitsOfExpiry)
				write(Line.Cvv, cvv)
				write(Line.Pin, pin)
				write(Line.CardHolder, cardholderName)
				write(Line.BillingAddress, billingAddress, isOptional = true)
			}
		is EditableItemDraft.Identity ->
			with(draft.data) {
				writeAll(title, notes, customFields, tags)
				write(Line.FirstName, firstName)
				write(Line.LastName, lastName)
				write(Line.MiddleName, middleName, isOptional = true)
				write(Line.Birthday, dateOfBirth, isOptional = true, dates::written)
				write(Line.Email, email, isOptional = true)
				write(Line.IdCard, identityCardNumber, isOptional = true)
				write(Line.Passport, passportNumber, isOptional = true)
				write(Line.License, driversLicense, isOptional = true)
				write(Line.SocialSecurity, ssn, isOptional = true)
				for (it in phoneNumbers) phones += Phone(it.id, it.label, it.number)
				for (it in this.addresses) this@fill.addresses += PostalAddress(it.id, it.street, it.zip, it.city, it.state, it.country)
				// The first one is always there to be filled in.
				if (this.addresses.isEmpty()) this@fill.addresses += PostalAddress()
			}
		is EditableItemDraft.Authenticator ->
			with(draft.data) {
				writeAll(title, notes, customFields, tags)
				write(Line.CodeKey, totpSecret)
				writeCode(title, totpAccountName, totpIssuer, settingsOf(totpAlgorithm, totpDigits, totpPeriod))
			}
	}
}

/** "0829" for "08/29", because the line comes by itself. Whatever an import brought along stays as it is. */
private fun digitsOfExpiry(date: String) = if (Regex("\\d\\d/\\d\\d").matches(date)) date.replace("/", "") else date

/** What nobody has to read in an address. Core writes it again. */
private fun shortWebsite(url: String): String {
	val rest = url.removePrefix("https://")
	val host = rest.removeSuffix("/")
	return if ('/' in host) rest else host
}

private fun settingsOf(algorithm: TotpAlgorithm?, digits: Int?, period: Long?) =
	CodeSettings().let { CodeSettings(algorithm ?: it.algorithm, digits ?: it.digits, period ?: it.period) }

/**
 * What to save, as somebody wrote it: Core brings it into its form and says which line cannot be right.
 * [before] keeps what this form does not show.
 */
fun EntryForm.draft(before: EditableItemDraft, dates: DateWriting): EditableItemDraft {
	fun of(line: Line, store: (String) -> String = { it }) = read(line, store)
	val title = of(Line.Title).orEmpty()
	val own =
		left(fields).map {
			CustomField(it.id, it.label.text.toString(), it.kind, it.value.text.toString())
		}
	val key = of(Line.CodeKey).orEmpty()
	val settings = code.takeIf { key.isNotEmpty() && Line.CodeSettings !in removed }
	/** Where an Item says nothing about its codes, it goes on saying nothing. */
	fun <T> stated(before: T?, now: T?, usual: T): T? = if (now == (before ?: usual)) before else now
	val usual = CodeSettings()
	val tags = tags.toList()
	return when (before) {
		is EditableItemDraft.Login ->
			EditableItemDraft.Login(
				before.data.copy(
					customFields = own,
					notes = of(Line.Note),
					password = of(Line.Password),
					tags = tags,
					title = title,
					totpAccountName = of(Line.CodeAccount),
					totpAlgorithm = stated(before.data.totpAlgorithm, settings?.algorithm, usual.algorithm),
					totpDigits = stated(before.data.totpDigits, settings?.digits, usual.digits),
					totpIssuer = of(Line.CodeIssuer),
					totpPeriod = stated(before.data.totpPeriod, settings?.period, usual.period),
					// Without a word about it Core keeps the key, so an empty one takes it away.
					totpSecret = key,
					url = of(Line.Website),
					urls = left(websites).map { it.written },
					username = of(Line.Username),
				),
			)
		is EditableItemDraft.SecureNote ->
			EditableItemDraft.SecureNote(before.data.copy(customFields = own, note = of(Line.Text).orEmpty(), tags = tags, title = title))
		is EditableItemDraft.CreditCard ->
			EditableItemDraft.CreditCard(
				before.data.copy(
					billingAddress = of(Line.BillingAddress),
					cardNumber = of(Line.CardNumber),
					cardholderName = of(Line.CardHolder),
					customFields = own,
					cvv = of(Line.Cvv),
					expiryDate = of(Line.CardExpiry),
					notes = of(Line.Note),
					pin = of(Line.Pin),
					tags = tags,
					title = title,
				),
			)
		is EditableItemDraft.Identity ->
			EditableItemDraft.Identity(
				before.data.copy(
					addresses =
						left(addresses).map { Address(it.city.text.toString(), it.country.text.toString(), it.id, it.state.text.toString(), it.street.text.toString(), it.zip.text.toString()) },
					customFields = own,
					dateOfBirth = of(Line.Birthday, dates::stored),
					driversLicense = of(Line.License),
					email = of(Line.Email),
					firstName = of(Line.FirstName),
					identityCardNumber = of(Line.IdCard),
					lastName = of(Line.LastName),
					middleName = of(Line.MiddleName),
					notes = of(Line.Note),
					passportNumber = of(Line.Passport),
					phoneNumbers = left(phones).map { PhoneNumber(it.id, it.kind, it.number.text.toString()) },
					ssn = of(Line.SocialSecurity),
					tags = tags,
					title = title,
				),
			)
		is EditableItemDraft.Authenticator ->
			EditableItemDraft.Authenticator(
				before.data.copy(
					customFields = own,
					notes = of(Line.Note),
					tags = tags,
					title = title,
					totpAccountName = of(Line.CodeAccount),
					totpAlgorithm = stated(before.data.totpAlgorithm, settings?.algorithm, usual.algorithm),
					totpDigits = stated(before.data.totpDigits, settings?.digits, usual.digits),
					totpIssuer = of(Line.CodeIssuer),
					totpPeriod = stated(before.data.totpPeriod, settings?.period, usual.period),
					totpSecret = key,
				),
			)
	}
}

/**
 * Without the key of the one-time codes, if nobody touched it. Core then keeps the one that is there, also
 * when somebody else has put in another one meanwhile.
 */
fun EditableItemDraft.withoutKnownKey(before: EditableItemDraft): EditableItemDraft =
	when (this) {
		is EditableItemDraft.Login -> {
			val known = (before as? EditableItemDraft.Login)?.data?.totpSecret.orEmpty()
			if (known.isEmpty() || known != data.totpSecret) this else EditableItemDraft.Login(data.copy(totpSecret = null))
		}
		is EditableItemDraft.Authenticator -> {
			val known = (before as? EditableItemDraft.Authenticator)?.data?.totpSecret
			if (known != data.totpSecret) this else EditableItemDraft.Authenticator(data.copy(totpSecret = ""))
		}
		else -> this
	}
