package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CornerBasedShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Ground
import com.bittery.mobile.ui.theme.Layer
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.oklch
import com.bittery.mobile.ui.theme.surface

private val lightGround = Ground(oklch(0.96f, 0.003f, 285f), oklch(0.9f, 0.006f, 285f), null)
private val darkGround = Ground(oklch(0.36f, 0.012f, 285f), oklch(0.29f, 0.012f, 285f), null)
private val lightInk = oklch(0.35f, 0.015f, 285f)
private val darkInk = oklch(0.93f, 0.005f, 285f)

fun initials(name: String): String {
	val parts = name.trim().split(Regex("\\s+")).filter(String::isNotEmpty)
	val letters = if (parts.size > 1) "${parts[0].first()}${parts[1].first()}" else name.trim().take(2)
	return letters.uppercase()
}

/** A person by the initials of the name, or a [sign] if it is nobody. */
@Composable
fun Avatar(
	name: String,
	modifier: Modifier = Modifier,
	size: Dp = Sizes.spacingTile,
	style: TextStyle = Type.mark,
	@DrawableRes sign: Int? = null,
	ground: Ground = if (look.isDark) darkGround else lightGround,
	layers: List<Layer> = look.shadowTile,
	picture: ImageBitmap? = null,
	shape: CornerBasedShape = Shapes.round,
) {
	Box(modifier.size(size).surface(shape, ground, layers), Alignment.Center) {
		if (picture != null) Image(picture, null, Modifier.fillMaxSize().clip(shape), contentScale = ContentScale.Crop)
		else if (sign != null) Sign(sign, size = size * 0.47f, tint = look.inkSoft)
		else
			Text(
				initials(name),
				// The picture has one size, so the letters in it do not grow with the text of the phone.
				Modifier.clearAndSetSemantics {},
				color = if (look.isDark) darkInk else lightInk,
				style = style.copy(fontSize = with(LocalDensity.current) { style.fontSize.value.dp.toSp() }),
			)
	}
}
