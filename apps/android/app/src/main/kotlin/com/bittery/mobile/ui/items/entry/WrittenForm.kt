package com.bittery.mobile.ui.items.entry

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.DraftPlace
import com.bittery.mobile.core.protocol.EditableItemDraft
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TotpAlgorithm
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** What Core keeps of a form over a Lock, sealed and in memory only. Files are not part of it, only their names. */
@Serializable
data class KeptForm(
	/** Nothing once Core has all of it, or if nobody has changed it. */
	val written: Written?,
	val files: Files,
) {
	/** What is still to be done about the files. */
	@Serializable
	data class Files(
		/** The names of those that somebody has chosen. */
		val missing: List<String> = emptyList(),
		/** The ones that the Item had by then. If another one has come since, it is no longer missing. */
		val known: Set<String> = emptySet(),
		val renamed: Map<String, String> = emptyMap(),
		val removed: Set<String> = emptySet(),
	) {
		val isNothing get() = missing.isEmpty() && renamed.isEmpty() && removed.isEmpty()

		override fun toString() = "Files"
	}

	@Serializable
	data class Written(
		/** The Item as it was when the form opened. Nothing for a new one. */
		val before: OpenedItem?,
		val start: EditableItemDraft,
		val form: WrittenForm,
	) {
		override fun toString() = "Written"
	}

	override fun toString() = "KeptForm"
}

/** [itemId] says which form it belongs to by now. Nothing for that of a new Item. */
class Kept(val itemId: String?, val form: KeptForm)

/** Two files can have the same name, so each of [others] takes only one along. */
fun List<String>.without(others: List<String>) = toMutableList().apply { others.forEach(::remove) }.toList()

/**
 * What somebody was writing when Bittery locked, or nothing. An app that was updated meanwhile may not understand it.
 * What was written about an Item that is gone, or that can only be read by now, is something new.
 */
suspend fun CoreClient.keptForm(accountId: String): Kept? {
	val answer = answer(RuntimeRequest.ReadDraft(accountId)) as? RuntimeResponse.DraftRead
	val draft = answer?.draft ?: return null
	val form = runCatching { Json.decodeFromString<KeptForm>(draft.content) }.getOrNull() ?: return null
	val itemId = (draft.place as? DraftPlace.Item)?.itemId ?: return Kept(null, form)
	val item = (observeOpen(ObservationRequest.OpenItem(accountId, itemId)).filterNotNull().firstOrNull() as RuntimeProjection.OpenItem?)?.value?.item
	val places = (observeOpen(ObservationRequest.ItemPlaces(accountId)).filterNotNull().firstOrNull() as RuntimeProjection.ItemPlaces?)?.value
	val canWrite = item != null && item.listed.deletedAt == null && places?.vaults?.find { it.vaultId == item.listed.vaultId }?.isWritable == true
	// Some of its files may have been changed before the Lock ended the rest.
	val now = item?.content?.attachments.orEmpty()
	val files = form.files.copy(missing = form.files.missing.without(now.filter { it.attachmentId !in form.files.known }.map { it.name }))
	if (form.written == null && (!canWrite || files.isNothing)) {
		answer(RuntimeRequest.DropDraft(accountId))
		return null
	}
	val written = form.written?.run { copy(before = before?.run { copy(content = content.copy(attachments = now)) }) }
	return if (canWrite) Kept(itemId, KeptForm(written, files))
	else Kept(null, KeptForm(written?.copy(before = null, form = written.form.copy(passkeys = emptyList())), KeptForm.Files(files.missing)))
}

/** Everything that somebody has written in a form. */
@Serializable
data class WrittenForm(
	val category: ItemCategory,
	val vaultId: String?,
	val texts: Map<Line, String>,
	val lines: Set<Line>,
	val websites: List<Website>,
	val phones: List<PhoneNumber>,
	val addresses: List<Address>,
	val fields: List<Field>,
	val passkeys: List<Passkey>,
	val tags: List<String>,
	val algorithm: TotpAlgorithm,
	val digits: Int,
	val period: Long,
	val removedLines: Set<Line>,
) {
	@Serializable data class Website(val stored: String, val shown: String, val text: String, val isRemoved: Boolean)

	@Serializable data class PhoneNumber(val id: String, val kind: String, val number: String, val isRemoved: Boolean)

	@Serializable data class Address(val id: String, val hasState: Boolean, val parts: List<String>, val isRemoved: Boolean)

	@Serializable data class Field(val id: String, val kind: CustomFieldKind, val label: String, val value: String, val isRemoved: Boolean)

	@Serializable data class Passkey(val credentialId: String, val website: String, val userName: String, val isRemoved: Boolean)

	override fun toString() = "WrittenForm"
}

fun EntryForm.written() =
	WrittenForm(
		category,
		vaultId,
		texts = Line.entries.associateWith { text(it).text.toString() }.filterValues(String::isNotEmpty),
		lines = lines.toSet(),
		websites = websites.map { WrittenForm.Website(it.stored, it.shown, it.address.text.toString(), it in removed) },
		phones = phones.map { WrittenForm.PhoneNumber(it.id, it.kind, it.number.text.toString(), it in removed) },
		addresses = addresses.map { address -> WrittenForm.Address(address.id, address.hasState, address.parts.map { it.text.toString() }, address in removed) },
		fields = fields.map { WrittenForm.Field(it.id, it.kind, it.label.text.toString(), it.value.text.toString(), it in removed) },
		passkeys = passkeys.map { WrittenForm.Passkey(it.credentialId, it.website, it.userName, it in removed) },
		tags = tags.toList(),
		algorithm = code.algorithm,
		digits = code.digits,
		period = code.period,
		removedLines = removed.filterIsInstance<Line>().toSet(),
	)

/** Writes it into a form that has just opened. What the Item had already stays the same part, so it still counts as known. */
fun EntryForm.goOn(from: WrittenForm) {
	vaultId = from.vaultId
	for (line in Line.entries) text(line).setTextAndPlaceCursorAtEnd(from.texts[line].orEmpty())
	lines.clear()
	lines += from.lines
	removed += from.removedLines
	val known = websites.toMutableList()
	replace(websites, from.websites, { it.isRemoved }) { written ->
		(known.find { it.stored == written.stored && it.stored.isNotEmpty() }?.also(known::remove) ?: AnotherWebsite(written.stored, written.shown)).apply { address.setTextAndPlaceCursorAtEnd(written.text) }
	}
	replace(phones, from.phones, { it.isRemoved }) { written ->
		(phones.find { it.id == written.id } ?: Phone(written.id)).apply {
			kind = written.kind
			number.setTextAndPlaceCursorAtEnd(written.number)
		}
	}
	replace(addresses, from.addresses, { it.isRemoved }) { written ->
		(addresses.find { it.id == written.id } ?: PostalAddress(written.id, hasState = written.hasState)).apply {
			parts.zip(written.parts) { part, text -> part.setTextAndPlaceCursorAtEnd(text) }
		}
	}
	replace(fields, from.fields, { it.isRemoved }) { written ->
		(fields.find { it.id == written.id } ?: OwnField(written.kind, written.id)).apply {
			label.setTextAndPlaceCursorAtEnd(written.label)
			value.setTextAndPlaceCursorAtEnd(written.value)
		}
	}
	replace(passkeys, from.passkeys, { it.isRemoved }) { written -> passkeys.find { it.credentialId == written.credentialId } ?: KnownPasskey(written.credentialId, written.website, written.userName) }
	tags.clear()
	tags += from.tags
	code = CodeSettings(from.algorithm, from.digits, from.period)
}

private fun <W, P : Part> EntryForm.replace(parts: MutableList<P>, written: List<W>, isRemoved: (W) -> Boolean, part: (W) -> P) {
	// Each of them is looked for among the ones that are here, so nothing goes before all are found.
	val next = written.map(part)
	parts.clear()
	parts += next
	removed += next.filterIndexed { at, _ -> isRemoved(written[at]) }
}
