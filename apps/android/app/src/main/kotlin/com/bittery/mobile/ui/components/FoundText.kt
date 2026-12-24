package com.bittery.mobile.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import com.bittery.mobile.ui.theme.look
import java.text.Normalizer

private val ACCENTS = Regex("[\\u0300-\\u036f]")

/** Small letters without their dots and accents, as Core compares them. */
private fun plain(text: String) = Normalizer.normalize(text.lowercase(), Normalizer.Form.NFKD).replace(ACCENTS, "")

/** The letters that somebody typed, for whoever wants them bright. */
fun foundIn(text: String, query: String): List<IntRange> {
	val small = plain(text)
	// A letter that became two would put every mark in the wrong place.
	if (query.isBlank() || small.length != text.length) return emptyList()
	return plain(query).split(Regex("\\s+")).filter(String::isNotEmpty).mapNotNull { word ->
		val places = generateSequence(small.indexOf(word)) { small.indexOf(word, it + 1) }.takeWhile { it >= 0 }.toList()
		// Better at the beginning of a word than in the middle of one.
		val start = places.find { it == 0 || !small[it - 1].isLetterOrDigit() } ?: places.firstOrNull()
		start?.let { it until it + word.length }
	}
}

/** A name in which the letters that somebody typed are bright and bold. */
@Composable
fun foundText(text: String, query: String): AnnotatedString {
	val bright = SpanStyle(look.ink, fontWeight = FontWeight.SemiBold)
	return buildAnnotatedString {
		append(text)
		for (part in foundIn(text, query)) addStyle(bright, part.first, part.last + 1)
	}
}
