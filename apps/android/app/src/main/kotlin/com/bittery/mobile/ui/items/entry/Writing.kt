package com.bittery.mobile.ui.items.entry

import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.OutputTransformation
import androidx.compose.foundation.text.input.TextFieldBuffer
import androidx.compose.foundation.text.input.delete
import androidx.compose.foundation.text.input.insert
import java.util.Locale

/** A number, however it is pasted. */
data class OnlyDigits(private val most: Int) : InputTransformation {
	override fun TextFieldBuffer.transformInput() {
		for (at in length - 1 downTo 0) if (!charAt(at).isDigit()) delete(at, at + 1)
		if (length > most) delete(most, length)
	}
}

/**
 * Puts signs between the groups of what somebody writes, and only where they read it: in the form stays
 * the text itself. Whatever is no such number or key, like something from an import, is shown as it is.
 */
data class Grouped(private val between: String, private val ends: (String) -> List<Int>) : OutputTransformation {
	override fun TextFieldBuffer.transformOutput() {
		val text = asCharSequence().toString()
		if (text.all { it in '0'..'9' || it in 'A'..'Z' || it in 'a'..'z' })
			for (end in ends(text).asReversed()) if (end < text.length) insert(end, between)
	}
}

private val everyFour = { text: String -> (4 until text.length step 4).toList() }

/** 4242 4242 4242 4242, as it stands on the card. American Express has groups of its own. */
val asCardNumber = Grouped(" ") { if (it.startsWith("34") || it.startsWith("37")) listOf(4, 10) else everyFour(it) }

val asExpiry = Grouped(" / ") { listOf(2) }

val asKey = Grouped(" ", everyFour)

/** How a date is written in the language of the app: its digits in this order, with this sign between them. */
class DateWriting(locale: Locale) {
	private val isDayFirst = locale.language == Locale.GERMAN.language
	val asDate = Grouped(if (isDayFirst) "." else "/") { listOf(2, 4) }

	/** "14051984" for "1984-05-14". Whatever an import brought along stays as it is. */
	fun written(stored: String): String {
		val (year, month, day) = STORED.matchEntire(stored)?.destructured ?: return stored
		return if (isDayFirst) day + month + year else month + day + year
	}

	/** Core says whether there is such a day. */
	fun stored(written: String): String {
		if (!WRITTEN.matches(written)) return written
		val (first, second) = written.chunked(2)
		val (day, month) = if (isDayFirst) first to second else second to first
		return "${written.drop(4)}-$month-$day"
	}

	private companion object {
		val STORED = Regex("(\\d{4})-(\\d{2})-(\\d{2})")
		val WRITTEN = Regex("\\d{8}")
	}
}
