package com.bittery.mobile.ui.components

import android.graphics.Bitmap
import androidx.core.graphics.scale
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** What is in the picture of a service, and how a tile shows it best. The Web reads it the same way. */
class PictureLook(
	val kind: Kind,
	/** A bright square of its own, which would dazzle in the dark. */
	val isPale: Boolean,
	val hue: Float,
	/** How strongly the ground takes the hue. Nothing if the mark has many colours. */
	val tint: Float,
	/** Width and place inside the tile, from 0 to 1. */
	val size: Float,
	val left: Float,
	val top: Float,
	/** How much brighter a deep colour has to be on a dark tile. */
	val brightness: Float,
) {
	/**
	 * `Own` brings its own square and fills the tile. A `Mark` lies on a ground in its own colour, `Dark` and
	 * `Light` marks have no colour and follow the theme.
	 */
	enum class Kind { Own, Mark, Dark, Light }
}

private const val SIDE = 48

/** The largest tile that a small picture still fills without getting blurred. */
private const val SHOWN_AT = 28f

fun lookOf(picture: Bitmap): PictureLook? {
	val pixels = IntArray(SIDE * SIDE)
	picture.scale(SIDE, SIDE).getPixels(pixels, 0, SIDE, 0, 0, SIDE, SIDE)
	return lookOfPixels(pixels, picture.width)
}

/** [pixels] is a square of 48, ARGB. */
fun lookOfPixels(pixels: IntArray, originalWidth: Int): PictureLook? {
	fun alphaAt(x: Int, y: Int) = pixels[y * SIDE + x] ushr 24
	var left = SIDE
	var top = SIDE
	var right = 0
	var bottom = 0
	var count = 0
	var light = 0f
	var colour = 0f
	var hueX = 0f
	var hueY = 0f
	for (y in 0 until SIDE) for (x in 0 until SIDE) {
		if (alphaAt(x, y) < 40) continue
		val pixel = pixels[y * SIDE + x]
		val (r, g, b) = Triple(pixel shr 16 and 255, pixel shr 8 and 255, pixel and 255)
		// The hue as a direction, as strong as the colour.
		hueX += r - (g + b) / 2f
		hueY += (g - b) * 0.866f
		left = min(left, x)
		right = max(right, x + 1)
		top = min(top, y)
		bottom = max(bottom, y + 1)
		count++
		light += r * 0.3f + g * 0.59f + b * 0.11f
		colour += maxOf(r, g, b) - minOf(r, g, b)
	}
	if (count == 0) return null
	light /= count
	val average = colour / count
	val width = right - left
	val height = bottom - top
	val middle = SIDE / 2
	val edges = listOf(middle to 1, 1 to middle, middle to SIDE - 2, SIDE - 2 to middle, 5 to 5, SIDE - 6 to 5)
	val fillsSquare = width > SIDE * 0.94 && height > SIDE * 0.94 && edges.all { (x, y) -> alphaAt(x, y) > 200 }
	val kind =
		when {
			fillsSquare -> PictureLook.Kind.Own
			average < 26 && light < 90 -> PictureLook.Kind.Dark
			average < 26 && light > 190 -> PictureLook.Kind.Light
			else -> PictureLook.Kind.Mark
		}
	// Marks get one optical size: long ones may be wider, small pictures never grow beyond their pixels.
	val wanted =
		when {
			width > height * 1.7f -> 0.74f
			count > width * height * 0.74f -> 0.66f
			else -> 0.6f
		}
	val size = if (fillsSquare) 1.02f else min(wanted * SIDE / max(width, height), originalWidth / SHOWN_AT)
	return PictureLook(
		kind,
		isPale = fillsSquare && light > 205,
		// The hue wheel of OKLCH starts about 30 degrees later.
		hue = ((atan2(hueY, hueX) * 180 / PI + 390) % 360).roundToInt().toFloat(),
		tint = if (hypot(hueX, hueY) > 0.8f * max(1f, colour)) 0.02f else 0f,
		size = size,
		left = 0.5f - (left + right) / 2f / SIDE * size,
		top = 0.5f - (top + bottom) / 2f / SIDE * size,
		brightness = if (kind == PictureLook.Kind.Mark && light < 112) min(3f, 138 / light) else 1f,
	)
}
