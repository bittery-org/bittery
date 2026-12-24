package com.bittery.mobile.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import androidx.compose.ui.unit.Dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** The notation of `tokens.css`. */
fun oklch(lightness: Float, chroma: Float, hue: Float, alpha: Float = 1f): Color {
	val angle = hue * PI.toFloat() / 180
	return Color(lightness, chroma * cos(angle), chroma * sin(angle), alpha, ColorSpaces.Oklab)
		.convert(ColorSpaces.Srgb)
}

/** One layer of a shadow, as CSS writes it. */
class Layer(val isInner: Boolean, val x: Dp, val y: Dp, val blur: Dp, val spread: Dp, val color: Color)

/** What lies under something: a light from above that ends at [height], or at the lower end. */
class Ground(val top: Color, val bottom: Color, val height: Dp?)
