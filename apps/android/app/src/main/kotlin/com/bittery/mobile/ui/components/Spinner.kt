package com.bittery.mobile.ui.components

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Whoever shows it says in words what is going on. */
@Composable
fun Spinner(modifier: Modifier = Modifier, size: Dp = 16.dp) {
	val color = LocalContentColor.current
	val turn by
		rememberInfiniteTransition(label = "spinner")
			.animateFloat(0f, 360f, infiniteRepeatable(tween(650, easing = LinearEasing)), label = "turn")
	Spacer(
		modifier.size(size).drawBehind {
			val line = 2.dp.toPx()
			val ring = Size(this.size.width - line, this.size.height - line)
			val corner = Offset(line / 2, line / 2)
			drawArc(color.copy(alpha = color.alpha * 0.3f), 0f, 360f, false, corner, ring, style = Stroke(line))
			drawArc(color, turn - 135, 90f, false, corner, ring, style = Stroke(line))
		},
	)
}
