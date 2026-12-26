package com.bittery.mobile.ui.items

import android.content.res.Resources
import androidx.annotation.StringRes
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.Address
import com.bittery.mobile.core.protocol.CustomField
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.IdentityItemData
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.PasswordHistoryEntry
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.PublicPasskey
import com.bittery.mobile.ui.AppWords
import com.bittery.mobile.ui.Words
import java.time.DateTimeException
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** One line of an open Item: what it is called, and what it says. */
class ItemValue(val label: String, val text: String, val isSecret: Boolean = false)

/** What stands below the steps of signing in. */
class RestOfItem(
	val notes: String?,
	val values: List<ItemValue>,
	val passkeys: List<PublicPasskey>,
	val earlier: List<PasswordHistoryEntry>,
	val tags: List<String>,
)

fun restOf(data: PublicItemDraft, words: Resources): RestOfItem {
	val locale = words.configuration.locales[0]
	fun value(@StringRes label: Int, text: String?, isSecret: Boolean = false) =
		listOfNotNull(text?.takeIf(String::isNotEmpty)?.let { ItemValue(words.getString(label), it, isSecret) })
	fun own(fields: List<CustomField>) =
		fields.filter { it.value.isNotEmpty() }.map {
			ItemValue(it.label.ifEmpty { words.getString(R.string.item_value_field) }, it.value, it.type == CustomFieldKind.Password)
		}
	return when (data) {
		is PublicItemDraft.Login ->
			with(data.data) {
				RestOfItem(notes, urls.flatMap { value(R.string.item_value_website, it) } + own(customFields), passkeys, passwordHistory, tags)
			}
		is PublicItemDraft.CreditCard ->
			with(data.data) {
				val values =
					value(R.string.item_value_pin, pin, isSecret = true) +
						value(R.string.item_value_holder, cardholderName) +
						value(R.string.item_value_billing_address, billingAddress)
				RestOfItem(notes, values + own(customFields), emptyList(), emptyList(), tags)
			}
		is PublicItemDraft.Identity ->
			with(data.data) {
				// With an address the name stands above it, as on a letter.
				val name = if (addresses.isEmpty()) value(R.string.item_value_name, fullName(this)) else emptyList()
				val values =
					name +
						value(R.string.item_value_birthday, dateOfBirth?.let { birthday(it, locale) }) +
						phoneNumbers.filter { it.number.isNotEmpty() }.map { ItemValue(phoneLabel(it.label, AppWords(words)), it.number) } +
						value(R.string.item_value_email, email) +
						value(R.string.item_value_ssn, ssn, isSecret = true) +
						value(R.string.item_value_id_card, identityCardNumber, isSecret = true) +
						value(R.string.item_value_passport, passportNumber, isSecret = true) +
						value(R.string.item_value_license, driversLicense, isSecret = true) +
						addresses.drop(1).flatMap { value(R.string.item_value_another_address, onLetter(it)) }
				RestOfItem(notes, values + own(customFields), emptyList(), emptyList(), tags)
			}
		is PublicItemDraft.Authenticator ->
			with(data.data) {
				val values =
					value(R.string.item_value_account, totpAccountName) +
						value(R.string.item_value_issuer, totpIssuer.takeIf { it != title })
				RestOfItem(notes, values + own(customFields), emptyList(), emptyList(), tags)
			}
		is PublicItemDraft.SecureNote ->
			with(data.data) { RestOfItem(null, own(customFields), emptyList(), emptyList(), tags) }
	}
}

private fun fullName(person: IdentityItemData) =
	listOfNotNull(person.firstName, person.middleName, person.lastName).filter(String::isNotEmpty).joinToString(" ")

/** An address as it stands on a letter. */
fun onLetter(address: Address, person: IdentityItemData? = null): String =
	listOf(
			person?.let(::fullName).orEmpty(),
			address.street,
			listOf(address.zip, address.city).filter(String::isNotEmpty).joinToString(" "),
			listOf(address.state, address.country).filter(String::isNotEmpty).joinToString(", "),
		)
		.filter(String::isNotEmpty)
		.joinToString("\n")

fun phoneLabel(label: String, words: Words) =
	when (label.lowercase()) {
		"" -> words.get(R.string.item_value_phone)
		"mobile" -> words.get(R.string.vaults_detail_items_form_identity_phone_type_mobile)
		"home" -> words.get(R.string.vaults_detail_items_form_identity_phone_type_home)
		"work" -> words.get(R.string.vaults_detail_items_form_identity_phone_type_work)
		"other" -> words.get(R.string.vaults_detail_items_form_identity_phone_type_other)
		else -> label
	}

private fun longDates(locale: Locale) = DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(locale)

/** Whatever is no date stays as it was written. */
fun birthday(text: String, locale: Locale) =
	try {
		LocalDate.parse(text).format(longDates(locale))
	} catch (_: DateTimeException) {
		text
	}

/** "12 October 2026", on the calendar of the person who reads it. Another client or an import may have written something else. */
fun longDate(moment: String, locale: Locale): String =
	try {
		OffsetDateTime.parse(moment).atZoneSameInstant(ZoneId.systemDefault()).format(longDates(locale))
	} catch (_: DateTimeException) {
		moment
	}

/** What a step shows. A code is no value of the Item: Core makes a new one every half minute. */
fun textOf(data: PublicItemDraft, step: ItemStep, website: String?): String =
	when (data) {
		is PublicItemDraft.Login ->
			when (step) {
				ItemStep.Address -> website ?: data.data.url.orEmpty()
				ItemStep.Username -> data.data.username.orEmpty()
				ItemStep.Password -> data.data.password.orEmpty()
				else -> ""
			}
		is PublicItemDraft.CreditCard ->
			when (step) {
				ItemStep.Number -> data.data.cardNumber.orEmpty().filterNot(Char::isWhitespace)
				ItemStep.Expiry -> data.data.expiryDate.orEmpty()
				ItemStep.Cvv -> data.data.cvv.orEmpty()
				else -> ""
			}
		is PublicItemDraft.SecureNote -> data.data.note
		is PublicItemDraft.Identity -> data.data.addresses.firstOrNull()?.let { onLetter(it, data.data) }.orEmpty()
		is PublicItemDraft.Authenticator -> ""
	}

/** Where the website of an Item is, if it has one that a browser opens. */
val OpenedItem.address: String?
	get() {
		val url = (content.data as? PublicItemDraft.Login)?.data?.url?.trim()
		if (url.isNullOrEmpty() || listed.website == null) return null
		return pageOf(url)
	}

/** The name of a website that somebody writes, for its picture. */
fun hostIn(website: String): String? = HOST.matchEntire(website.trim())?.run { groupValues[1] }

private val HOST = Regex("""(?:https?://)?(?:[^\s/?#@]*@)?((?:[^\s.:/?#@]+\.)+[^\s.:/?#@]{2,})(?::\d*)?(?:[/?#].*)?""", RegexOption.IGNORE_CASE)

/** Nobody types the beginning, and without one it is encrypted. */
fun pageOf(website: String) = if (Regex("https?://.*", RegexOption.IGNORE_CASE).matches(website)) website else "https://$website"
