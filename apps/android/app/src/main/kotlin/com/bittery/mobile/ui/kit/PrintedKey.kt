package com.bittery.mobile.ui.kit

import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldBuffer
import androidx.compose.ui.text.TextRange

/** The two keys of the Emergency Kit, as they are printed. Core says whether one is right. */
enum class PrintedKey(val prefix: String, private vararg val groups: Int) {
	Secret("A3-", 2, 6, 6, 5, 5, 5),
	Recovery("R1-", 2, 6, 6, 5, 5, 5, 5, 5);

	private val length = groups.sum()

	/** How many letters and digits are not there yet. */
	fun missing(key: CharSequence) = length - key.count(Char::isLetterOrDigit)

	/** Finds a typing error before anything is sent: only these signs are ever printed. */
	fun hasOnlyItsSigns(key: String) = key.drop(prefix.length).all { it in 'A'..'Z' || it in '2'..'7' || it == '-' }

	/** Letters and digits in the groups that are printed on the kit. */
	fun grouped(raw: CharSequence): String {
		var rest = withBeginning(raw)
		return groups
			.map { size -> rest.take(size).also { rest = rest.drop(size) } }
			.filter(String::isNotEmpty)
			.joinToString("-")
	}

	/**
	 * Whoever sees "A3-" standing there already types only what follows. A key of another kind keeps its own
	 * beginning, so that the page can say which one it is: no key has a 1 anywhere else.
	 */
	private fun withBeginning(raw: CharSequence): String {
		val signs = raw.toString().uppercase().filter { it in 'A'..'Z' || it in '0'..'9' }
		val beginning = prefix.dropLast(1)
		val isAnother = signs.getOrNull(1) == '1' || ANOTHER.containsMatchIn(raw)
		// One sign alone does not tell yet.
		return if (signs.length < 2 || signs.startsWith(beginning) || isAnother) signs else beginning + signs
	}

	private companion object {
		val ANOTHER = Regex("^\\s*[A-Za-z]\\d-")
	}
}

/** Puts what somebody writes into the groups. The caret stays behind the same sign. */
class GroupedKey(private val key: PrintedKey) : InputTransformation {
	override fun TextFieldBuffer.transformInput() {
		val typed = asCharSequence().toString()
		val grouped = key.grouped(typed)
		if (grouped == typed) return
		val isSign = Char::isLetterOrDigit
		// What is put in front moves the caret along.
		val added = (grouped.count(isSign) - typed.count(isSign)).coerceAtLeast(0)
		var left = typed.take(selection.end).count(isSign) + added
		replace(0, length, grouped)
		val at = grouped.indexOfFirst { left == 0 || (isSign(it) && --left < 0) }
		if (at < 0) selection = TextRange(length) else placeCursorBeforeCharAt(at)
	}
}
