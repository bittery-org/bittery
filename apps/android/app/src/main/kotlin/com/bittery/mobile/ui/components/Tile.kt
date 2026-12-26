package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import com.bittery.mobile.platform.Picture
import com.bittery.mobile.ui.theme.Ground
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.oklch
import com.bittery.mobile.ui.theme.surface

private val HUES = floatArrayOf(18f, 48f, 84f, 150f, 196f, 236f, 262f, 330f)

/** The same name has the same colour everywhere, also on the Web. */
private fun hueOf(name: String): Float {
	val hash = name.fold(7u) { hash, letter -> hash * 31u + letter.code.toUInt() }
	return HUES[(hash % HUES.size.toUInt()).toInt()]
}

/** The picture of an Item: the mark of the service, else a sign, else the first letter. */
@Composable
fun Tile(
	/** Gives the letter and its colour while there is no picture. */
	name: String,
	modifier: Modifier = Modifier,
	size: Dp = Sizes.spacingTile,
	picture: Picture? = null,
	@DrawableRes sign: Int? = null,
	signSize: Dp = size * 0.56f,
	/** A picture that comes with the app and fills the tile. */
	@DrawableRes drawn: Int? = null,
) {
	val isDark = look.isDark
	val ink =
		when {
			sign == null && picture == null && drawn == null -> if (isDark) oklch(0.96f, 0.02f, hueOf(name)) else Color.White
			else -> if (isDark) oklch(0.87f, 0.008f, 285f) else oklch(0.38f, 0.018f, 285f)
		}
	val isLetter = picture == null && sign == null && drawn == null
	Box(
		modifier
			.size(size)
			.surface(Shapes.mark, if (isLetter) letterGround(hueOf(name), isDark) else pictureGround(picture?.look, isDark), look.shadowTile)
			.clip(Shapes.mark)
			.clearAndSetSemantics {},
		Alignment.Center,
	) {
		when {
			picture != null -> Box(Modifier.fillMaxSize().shows(picture, isDark))
			drawn != null -> Image(painterResource(drawn), null, Modifier.fillMaxSize())
			sign != null -> Sign(sign, size = signSize, tint = ink)
			else ->
				Text(
					name.trim().take(1).uppercase(),
					color = ink,
					// The tile has one size, so the letter in it does not grow with the text of the phone.
					style =
						Type.row.copy(
							fontSize = with(LocalDensity.current) { (size * 0.47f).toSp() },
							fontWeight = FontWeight.SemiBold,
							lineHeight = 1.em,
						),
				)
		}
	}
}

private fun letterGround(hue: Float, isDark: Boolean) =
	if (isDark) Ground(oklch(0.46f, 0.065f, hue), oklch(0.375f, 0.06f, hue), null)
	else Ground(oklch(0.545f, 0.09f, hue), oklch(0.485f, 0.09f, hue), null)

private fun pictureGround(look: PictureLook?, isDark: Boolean): Ground {
	val isMark = look?.kind == PictureLook.Kind.Mark
	return when {
		isMark && isDark -> Ground(oklch(0.32f, look.tint, look.hue), oklch(0.262f, look.tint, look.hue), null)
		isMark -> Ground(oklch(0.99f, 0.005f, look.hue), oklch(0.955f, 0.012f, look.hue), null)
		isDark -> Ground(oklch(0.32f, 0.011f, 285f), oklch(0.262f, 0.011f, 285f), null)
		else -> Ground(oklch(0.985f, 0.011f, 285f), oklch(0.945f, 0.011f, 285f), null)
	}
}

private fun Modifier.shows(picture: Picture, isDark: Boolean): Modifier {
	val image = picture.bitmap.asImageBitmap()
	val look = picture.look
	val filter =
		when {
			look.kind == PictureLook.Kind.Light && !isDark -> inverted(0.88f)
			!isDark -> null
			look.isPale -> brighter(0.94f)
			look.kind == PictureLook.Kind.Dark -> inverted(1f)
			look.kind == PictureLook.Kind.Mark && look.brightness != 1f -> brighter(look.brightness)
			else -> null
		}
	return drawBehind {
		val side = Size(size.width * look.size, size.width * look.size)
		translate(size.width * look.left, size.height * look.top) {
			scale(side.width / image.width, side.height / image.height, pivot = Offset.Zero) {
				drawImage(image, colorFilter = filter)
			}
		}
	}
}

private fun brighter(by: Float) = ColorFilter.colorMatrix(ColorMatrix().apply { setToScale(by, by, by, 1f) })

/** As the filter `invert` of CSS. */
private fun inverted(part: Float): ColorFilter {
	val turn = 1 - 2 * part
	val add = part * 255
	return ColorFilter.colorMatrix(
		ColorMatrix(
			floatArrayOf(turn, 0f, 0f, 0f, add, 0f, turn, 0f, 0f, add, 0f, 0f, turn, 0f, add, 0f, 0f, 0f, 1f, 0f),
		),
	)
}
