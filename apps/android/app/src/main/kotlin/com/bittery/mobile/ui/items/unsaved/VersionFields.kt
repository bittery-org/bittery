package com.bittery.mobile.ui.items.unsaved

import androidx.annotation.StringRes
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CustomField
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.TotpAlgorithm
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.items.birthday
import com.bittery.mobile.ui.items.onLetter
import com.bittery.mobile.ui.items.phoneLabel
import java.util.Locale

/** One thing that the two versions of an Item say differently. */
class DifferingField(val name: String, val label: String, val own: String, val theirs: String, val isSecret: Boolean)

private class Said(val name: String, @StringRes val label: Int, text: String?, val isSecret: Boolean = false) {
	val text = text?.ifEmpty { null }
}

/** Only what differs is a question. A field that this app does not know is named, but not shown. */
fun ItemProjection.differingFields(words: Words, locale: Locale): List<DifferingField> {
	val version = ownVersion ?: return emptyList()
	val own = said(version.data, version.hasTotp, words, locale)
	val theirs = said(data, hasTotp, words, locale)
	val order = own.map(Said::name)
	return version.differs.sortedBy { name -> order.indexOf(name).takeIf { it >= 0 } ?: order.size }.map { name ->
		val (mine, other) = own.find { it.name == name } to theirs.find { it.name == name }
		val (one, another) = (mine?.text ?: words.get(R.string.version_nothing)) to (other?.text ?: words.get(R.string.version_nothing))
		// The key of the codes is in no list, so nobody can see how the two differ.
		val isUnseen = one == another
		DifferingField(
			name,
			(mine ?: other)?.let { words.get(it.label) } ?: name,
			if (isUnseen) words.get(R.string.version_own_differs) else one,
			if (isUnseen) words.get(R.string.version_theirs_differs) else another,
			isSecret = !isUnseen && (mine ?: other)?.isSecret == true,
		)
	}
}

/** By the names that Core gives, in the order of an open Item. */
private fun said(data: PublicItemDraft, hasTotp: Boolean, words: Words, locale: Locale): List<Said> {
	fun codes(account: String?, issuer: String?, digits: Int?, algorithm: TotpAlgorithm?, period: Long?) =
		listOf(
			Said("totpSecret", R.string.form_code_key, words.get(R.string.version_has_key).takeIf { hasTotp }),
			Said("totpAccountName", R.string.item_value_account, account),
			Said("totpIssuer", R.string.item_value_issuer, issuer),
			Said("totpDigits", R.string.form_code_digits_label, digits?.toString()),
			Said("totpAlgorithm", R.string.form_code_algorithm, algorithm?.name?.uppercase()),
			Said("totpPeriod", R.string.form_code_period, period?.toString()),
		)
	fun all(title: String, ofKind: List<Said>, notes: String?, fields: List<CustomField>, tags: List<String>) =
		listOf(Said("title", R.string.item_value_entry_name, title)) +
			ofKind +
			Said("notes", R.string.item_value_note, notes, isSecret = true) +
			Said("customFields", R.string.version_own_fields, fields.joinToString("\n") { "${it.label}: ${it.value}" }, isSecret = true) +
			Said("tags", R.string.tags, tags.joinToString(", "))
	return when (data) {
		is PublicItemDraft.Login ->
			with(data.data) {
				val login =
					listOf(
						Said("username", R.string.item_step_username, username),
						Said("password", R.string.item_step_password, password, isSecret = true),
						Said("url", R.string.item_value_website, url),
						Said("urls", R.string.item_value_websites, urls.joinToString("\n")),
						Said("note", R.string.item_value_note, note, isSecret = true),
					)
				all(title, login + codes(totpAccountName, totpIssuer, totpDigits, totpAlgorithm, totpPeriod), notes, customFields, tags)
			}
		is PublicItemDraft.SecureNote -> with(data.data) { all(title, listOf(Said("note", R.string.item_value_note, note, isSecret = true)), notes, customFields, tags) }
		is PublicItemDraft.CreditCard ->
			with(data.data) {
				val card =
					listOf(
						Said("cardNumber", R.string.item_step_number, cardNumber, isSecret = true),
						Said("expiryDate", R.string.item_step_expiry, expiryDate),
						Said("cvv", R.string.item_step_cvv, cvv, isSecret = true),
						Said("pin", R.string.item_value_pin, pin, isSecret = true),
						Said("cardholderName", R.string.item_value_holder, cardholderName),
						Said("billingAddress", R.string.item_value_billing_address, billingAddress),
					)
				all(title, card, notes, customFields, tags)
			}
		is PublicItemDraft.Identity ->
			with(data.data) {
				val identity =
					listOf(
						Said("firstName", R.string.form_first_name, firstName),
						Said("middleName", R.string.form_middle_name, middleName),
						Said("lastName", R.string.form_last_name, lastName),
						Said("dateOfBirth", R.string.item_value_birthday, dateOfBirth?.let { birthday(it, locale) }),
						Said("email", R.string.item_value_email, email),
						Said("phoneNumbers", R.string.item_value_phone, phoneNumbers.joinToString("\n") { "${phoneLabel(it.label, words)}: ${it.number}" }),
						Said("addresses", R.string.item_step_postal_address, addresses.joinToString("\n\n") { onLetter(it) }),
						Said("ssn", R.string.item_value_ssn, ssn, isSecret = true),
						Said("identityCardNumber", R.string.item_value_id_card, identityCardNumber, isSecret = true),
						Said("passportNumber", R.string.item_value_passport, passportNumber, isSecret = true),
						Said("driversLicense", R.string.item_value_license, driversLicense, isSecret = true),
					)
				all(title, identity, notes, customFields, tags)
			}
		is PublicItemDraft.Authenticator -> with(data.data) { all(title, codes(totpAccountName, totpIssuer, totpDigits, totpAlgorithm, totpPeriod), notes, customFields, tags) }
	}
}
