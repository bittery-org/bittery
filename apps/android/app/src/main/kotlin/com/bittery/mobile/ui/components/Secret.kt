package com.bittery.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.OutputTransformation
import androidx.compose.foundation.text.input.TextFieldBuffer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet

/** A secret that somebody wants to see. Digits and signs each have a colour, so nobody takes an l for a 1. */
@Composable
fun Secret(text: String, modifier: Modifier = Modifier, style: TextStyle = Type.lead) {
	val (digit, sign) = look.brand to look.symbol
	Text(
		buildAnnotatedString {
			for (letter in text)
				when {
					letter.isDigit() -> withStyle(SpanStyle(digit)) { append(letter) }
					letter.isLetter() || letter.isWhitespace() || letter.isSurrogate() -> append(letter)
					else -> withStyle(SpanStyle(sign)) { append(letter) }
				}
		},
		modifier,
		style = style.copy(fontFamily = Type.secret.fontFamily, fontFeatureSettings = Type.secret.fontFeatureSettings).quiet,
	)
}

/** The same colours while somebody writes. */
private data class Coloring(private val digit: Color, private val sign: Color) : OutputTransformation {
	override fun TextFieldBuffer.transformOutput() {
		for (at in 0 until length) {
			val letter = charAt(at)
			when {
				letter.isDigit() -> addStyle(SpanStyle(digit), at, at + 1)
				!letter.isLetter() && !letter.isWhitespace() && !letter.isSurrogate() -> addStyle(SpanStyle(sign), at, at + 1)
			}
		}
	}
}

@Composable fun colored(): OutputTransformation = Coloring(look.brand, look.symbol)

/** Always as many dots, whatever is behind them: their number would tell how long it is. */
@Composable
fun HiddenSecret(
	modifier: Modifier = Modifier,
	isBig: Boolean = false,
	/** The last four digits of a card, which everybody may see. */
	end: String? = null,
	/** Only for what always has as many signs, like a security code. */
	length: Int = 8,
) {
	val said = if (end == null) stringResource(R.string.ui_hidden) else stringResource(R.string.ui_ends_in, end)
	Row(
		modifier.height(24.dp).clearAndSetSemantics { contentDescription = said },
		Arrangement.spacedBy(if (isBig) 8.dp else 5.dp),
		Alignment.CenterVertically,
	) {
		repeat(if (end == null) length else 4) {
			Box(Modifier.size(if (isBig) 9.dp else 5.dp).background(if (isBig) look.ink else look.inkSoft, Shapes.round))
		}
		if (end != null) Text(end, style = Type.lead.copy(fontFamily = Type.secret.fontFamily).medium)
	}
}
