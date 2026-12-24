package com.bittery.mobile.ui.outside

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.look

/**
 * The list, asleep. These widths are invented and the same for everybody: neither how many Items somebody
 * has nor how long their names are may show on a locked screen.
 */
private val WIDTHS = listOf(34, 52, 41, 62, 29, 48, 37, 56, 44, 31, 58, 39)

@Composable
fun SleepingRows(modifier: Modifier = Modifier) {
	val ink = look.ink
	Column(
		modifier
			.clipToBounds()
			.graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
			.drawWithContent {
				drawContent()
				val dawn = 80.dp.toPx() / size.height
				val fade = arrayOf(0f to Color.Transparent, dawn to Color.Black, 0.92f to Color.Transparent)
				drawRect(Brush.verticalGradient(*fade), blendMode = BlendMode.DstIn)
			}
			.wrapContentHeight(Alignment.Top, unbounded = true),
	) {
		for (width in WIDTHS)
			Row(
				Modifier.height(Sizes.spacingRow).padding(horizontal = Sizes.spacingInset),
				Arrangement.spacedBy(Sizes.spacingMid),
				Alignment.CenterVertically,
			) {
				Spacer(Modifier.size(Sizes.spacingTile).background(ink.copy(alpha = 0.06f), Shapes.mark))
				// Writing that nobody can read, in whole dots.
				Canvas(Modifier.fillMaxWidth(width / 100f).height(4.dp)) {
					val step = 8.dp.toPx()
					repeat((size.width / step).toInt()) { dot ->
						drawCircle(ink.copy(alpha = 0.3f), 1.9.dp.toPx(), Offset(dot * step + 2.dp.toPx(), center.y))
					}
				}
			}
	}
}
