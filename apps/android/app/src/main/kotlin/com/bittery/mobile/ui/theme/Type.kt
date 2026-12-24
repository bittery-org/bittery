package com.bittery.mobile.ui.theme

import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.bittery.mobile.R

private val weights =
	listOf(FontWeight.Normal, Sizes.weightQuiet, FontWeight.Medium, Sizes.weightStrong, FontWeight.SemiBold)

/** Inter is drawn differently for large and small writing, as a browser does it by itself. */
private fun inter(size: TextUnit) =
	FontFamily(
		weights.map { weight ->
			Font(
				R.font.inter,
				weight,
				variationSettings =
					FontVariation.Settings(
						weight,
						FontStyle.Normal,
						FontVariation.Setting("opsz", size.value.coerceIn(14f, 32f)),
					),
			)
		},
	)

private val mono =
	FontFamily(
		weights.map { weight ->
			Font(R.font.geist_mono, weight, variationSettings = FontVariation.Settings(weight, FontStyle.Normal))
		},
	)

private fun writing(
	size: TextUnit,
	weight: FontWeight = FontWeight.Normal,
	tracking: TextUnit = (-0.006).em,
	lineHeight: TextUnit = 1.45.em,
) =
	TextStyle(
		fontFamily = inter(size),
		fontSize = size,
		fontWeight = weight,
		letterSpacing = tracking,
		lineHeight = lineHeight,
		lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
		fontFeatureSettings = "cv05, calt",
	)

/** The sizes of `tokens.css`, each with its usual weight. */
object Type {
	val mark = writing(Sizes.textMark, FontWeight.SemiBold, tracking = 0.em)
	val tiny = writing(Sizes.textTiny)
	val small = writing(Sizes.textSmall)
	val row = writing(Sizes.textRow)
	val value = writing(Sizes.textValue)
	val lead = writing(Sizes.textLead, FontWeight.SemiBold, Sizes.trackingLead)
	val big = writing(Sizes.textBig, FontWeight.SemiBold, Sizes.trackingTitle)
	val title = writing(Sizes.textTitle, FontWeight.SemiBold, Sizes.trackingTitle, 28.sp)
	val hero = writing(Sizes.textHero, FontWeight.SemiBold, Sizes.trackingHero, 1.2.em)
	val secret = row.copy(fontFamily = mono, letterSpacing = 0.em, fontFeatureSettings = "zero")
}

val TextStyle.quiet get() = copy(fontWeight = Sizes.weightQuiet)
val TextStyle.medium get() = copy(fontWeight = FontWeight.Medium)
val TextStyle.strong get() = copy(fontWeight = Sizes.weightStrong)

/** Numbers that run keep their place. */
val TextStyle.tabular get() = copy(fontFeatureSettings = "$fontFeatureSettings, tnum")
