package com.bittery.mobile.ui.items.entry

import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableStateSetOf
import androidx.compose.runtime.setValue
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.TotpAlgorithm
import com.bittery.mobile.core.read
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.text
import java.util.UUID
import kotlinx.coroutines.flow.first

/** Something in the form that somebody can add and take away again. */
sealed interface Part

/** The lines that an Item has at most once. The last two have no text of their own. */
enum class Line(@StringRes val label: Int) : Part {
	Title(R.string.item_value_name),
	Website(R.string.item_value_website),
	Username(R.string.item_step_username),
	Password(R.string.item_step_password),
	CodeKey(R.string.form_code_key),
	CodeAccount(R.string.item_value_account),
	CodeIssuer(R.string.item_value_issuer),
	Text(R.string.form_text),
	CardNumber(R.string.item_step_number),
	CardExpiry(R.string.item_step_expiry),
	Cvv(R.string.item_step_cvv),
	Pin(R.string.item_value_pin),
	CardHolder(R.string.form_holder),
	BillingAddress(R.string.item_value_billing_address),
	FirstName(R.string.form_first_name),
	LastName(R.string.form_last_name),
	MiddleName(R.string.form_middle_name),
	Birthday(R.string.item_value_birthday),
	Email(R.string.item_value_email),
	IdCard(R.string.item_value_id_card),
	Passport(R.string.item_value_passport),
	License(R.string.item_value_license),
	SocialSecurity(R.string.item_value_ssn),
	Note(R.string.item_value_note),
	CodeSettings(R.string.form_code_kind),
	Tags(R.string.tags);

	/** Whether an Item of this kind can have it. */
	fun fits(category: ItemCategory) =
		when (this) {
			Title, CodeSettings, Tags -> true
			Note -> category != ItemCategory.SecureNote
			Text -> category == ItemCategory.SecureNote
			Website, Username, Password -> category == ItemCategory.Login
			CodeKey, CodeAccount, CodeIssuer -> category == ItemCategory.Login || category == ItemCategory.Authenticator
			CardNumber, CardExpiry, Cvv, Pin, CardHolder, BillingAddress -> category == ItemCategory.CreditCard
			FirstName, LastName, MiddleName, Birthday, Email, IdCard, Passport, License, SocialSecurity -> category == ItemCategory.Identity
		}
}

class AnotherWebsite(private val stored: String = "", private val shown: String = stored) : Part {
	val address = TextFieldState(shown)

	/** As it was, if nobody has touched it. */
	val written get() = address.text.toString().let { if (it == shown) stored else it }
}

class Phone(val id: String = newId(), kind: String = "Mobile", number: String = "") : Part {
	/** As it is stored. An import may have brought a word that Bittery does not know. */
	var kind by mutableStateOf(kind)
	val number = TextFieldState(number)
}

class PostalAddress(
	val id: String = newId(),
	street: String = "",
	zip: String = "",
	city: String = "",
	state: String = "",
	country: String = "",
) : Part {
	val street = TextFieldState(street)
	val zip = TextFieldState(zip)
	val city = TextFieldState(city)
	val state = TextFieldState(state)
	val country = TextFieldState(country)

	/** Only few countries have one in their addresses. */
	val hasState = state.isNotEmpty()
	val parts get() = listOf(this.street, this.zip, this.city, this.state, this.country)
}

/** A field that somebody names themselves. */
class OwnField(val kind: CustomFieldKind, val id: String = newId(), label: String = "", value: String = "") : Part {
	val isSecret get() = kind == CustomFieldKind.Password
	val label = TextFieldState(label)
	val value = TextFieldState(value)
}

/** What somebody picked on this phone. It is only opened when the form is saved. */
class NewFile(val name: String, val size: Long, val type: String, val open: suspend () -> Int?)

class AttachedFile(
	val id: String = newId(),
	name: String,
	val size: Long,
	/** Nothing for one that the Item has already. */
	val new: NewFile? = null,
) : Part {
	val name = TextFieldState(name)
}

/** It comes from its website. Here somebody can only take it away. */
class KnownPasskey(val credentialId: String, val website: String, val userName: String) : Part

data class CodeSettings(val algorithm: TotpAlgorithm = TotpAlgorithm.Sha1, val digits: Int = 6, val period: Long = 30)

private fun newId() = UUID.randomUUID().toString()

/**
 * What somebody writes about one Item, new or not. It belongs to a ViewModel, because `remember` would
 * lose it and a saved state would write it down.
 */
class EntryForm(category: ItemCategory, vaultId: String?) {
	var category by mutableStateOf(category)
		private set

	var vaultId by mutableStateOf(vaultId)

	private val texts = Line.entries.associateWith { TextFieldState() }

	/** The lines that somebody has added. The others belong to every Item of the kind. */
	val lines = mutableStateSetOf<Line>()
	val websites = mutableStateListOf<AnotherWebsite>()
	val phones = mutableStateListOf<Phone>()
	val addresses = mutableStateListOf<PostalAddress>()
	val fields = mutableStateListOf<OwnField>()
	val files = mutableStateListOf<AttachedFile>()
	val passkeys = mutableStateListOf<KnownPasskey>()
	val tags = mutableStateListOf<String>()
	var code by mutableStateOf(CodeSettings())

	/** What goes when the form is saved. Until then somebody can bring it back. */
	val removed = mutableStateSetOf<Part>()

	/** What was here when the form opened. A secret among it starts hidden. */
	var stored by mutableStateOf<Set<Part>>(emptySet())
		private set

	/** What somebody has just added. It takes the focus. */
	var fresh by mutableStateOf<Part?>(null)

	/** Somebody wanted to save without one. */
	var isVaultMissing by mutableStateOf(false)

	/** The line that cannot be saved like this. */
	var problem by mutableStateOf<Line?>(null)

	init {
		addWhatIsAsked()
	}

	fun text(line: Line) = texts.getValue(line)

	/** How a line is shown, and how it is stored, for the ones where that is not the same. */
	private val known = mutableMapOf<Line, Pair<String, String>>()

	/** Fills [line] with what is [stored]. */
	fun show(line: Line, stored: String, shown: String = stored) {
		text(line).setTextAndPlaceCursorAtEnd(shown)
		known[line] = shown to stored
	}

	/** What stands in [line], as it was if nobody has touched it. [store] turns anything else into its stored form. */
	fun read(line: Line, store: (String) -> String = { it }): String? {
		if (line in removed) return null
		val text = text(line).text.toString()
		return known[line]?.takeIf { it.first == text }?.second ?: store(text)
	}

	fun has(line: Line) = line in lines

	val hasCode get() = category == ItemCategory.Authenticator || text(Line.CodeKey).text.isNotEmpty()

	/** Another kind of Item. What it has no line for stays here, for whoever changes back. */
	fun turnInto(category: ItemCategory, isNew: Boolean = true) {
		// The text of a note is the remark of every other kind.
		if ((category == ItemCategory.SecureNote) != (this.category == ItemCategory.SecureNote)) {
			val (from, to) = if (category == ItemCategory.SecureNote) Line.Note to Line.Text else Line.Text to Line.Note
			val remark = text(from).text.toString()
			if (remark.isNotEmpty() && from !in removed) {
				text(to).setTextAndPlaceCursorAtEnd(remark)
				text(from).clearText()
				if (to == Line.Note) lines += to
			}
		}
		this.category = category
		if (category == ItemCategory.Login && text(Line.CodeKey).text.isNotEmpty()) lines += Line.CodeKey
		problem = null
		fresh = null
		if (isNew) addWhatIsAsked()
	}

	/** What somebody wrote and this kind has no line for. It would not be saved. */
	val leftover: List<Part>
		get() =
			Line.entries.filter { !it.fits(category) && it !in removed && text(it).text.isNotBlank() } +
				(if (category == ItemCategory.Login) emptyList() else left(websites)) +
				(if (category == ItemCategory.Identity) emptyList() else left(phones) + left(addresses))

	/** What the form of a new identity asks for. Everything else can be added. */
	private fun addWhatIsAsked() {
		if (category != ItemCategory.Identity) return
		lines += listOf(Line.Birthday, Line.Email, Line.IdCard)
		if (addresses.isEmpty()) addresses += PostalAddress()
		if (phones.isEmpty()) phones += Phone()
	}

	fun add(part: Part) {
		when (part) {
			is Line -> lines += part
			is AnotherWebsite -> websites += part
			is Phone -> phones += part
			is PostalAddress -> addresses += part
			is OwnField -> fields += part
			is AttachedFile -> files += part
			is KnownPasskey -> passkeys += part
		}
		fresh = part
	}

	/** Without what goes, and without what somebody added and left empty. */
	fun <T : Part> left(parts: List<T>): List<T> = parts.filter { it !in removed && (it in stored || !isEmpty(it)) }

	/** With something in it, it only goes when the form is saved. Something empty is gone at once. */
	fun remove(part: Part) {
		if (!isEmpty(part)) {
			removed += part
			return
		}
		when (part) {
			is Line -> {
				lines -= part
				if (part == Line.CodeSettings) code = CodeSettings()
			}
			is AnotherWebsite -> websites -= part
			is Phone -> phones -= part
			is PostalAddress -> addresses -= part
			is OwnField -> fields -= part
			is AttachedFile -> files -= part
			is KnownPasskey -> passkeys -= part
		}
	}

	/** Without any the line goes. */
	fun setTags(next: List<String>) {
		tags.clear()
		tags += next
		if (next.isEmpty()) lines -= Line.Tags else lines += Line.Tags
	}

	fun bringBack(part: Part) {
		removed -= part
	}

	private fun isEmpty(part: Part) =
		when (part) {
			is Line -> text(part).text.isEmpty()
			is AnotherWebsite -> part.address.text.isBlank()
			is Phone -> part.number.text.isBlank()
			is PostalAddress -> part.parts.all { it.text.isBlank() }
			is OwnField -> part.label.text.isBlank() && part.value.text.isEmpty()
			// Only this phone has it, and nothing is lost there.
			is AttachedFile -> part.new != null
			is KnownPasskey -> false
		}

	/** From here on, everything that is in the form counts as known. */
	fun begin() {
		stored = buildSet {
			addAll(Line.entries.filter { text(it).text.isNotEmpty() })
			addAll(fields)
			addAll(websites)
			addAll(phones)
			addAll(addresses.filter { address -> address.parts.any { it.text.isNotEmpty() } })
		}
	}

	/** Nothing that somebody wrote stays behind. */
	fun forget() {
		texts.values.forEach { it.clearText() }
		for (field in fields) field.value.clearText()
	}
}
