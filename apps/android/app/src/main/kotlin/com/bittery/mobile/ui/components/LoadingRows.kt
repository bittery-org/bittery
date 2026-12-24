package com.bittery.mobile.ui.components

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.StartOffset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.look

private val WIDTHS = listOf(34, 52, 28, 42, 58, 32, 46, 38, 50, 30, 44, 36)

/** Twelve grey rows exactly where the real ones will be. They only start to pulse if it takes a while. */
@Composable
fun LoadingRows(modifier: Modifier = Modifier) {
	val said = stringResource(R.string.items_loading)
	val pulse by
		rememberInfiniteTransition(label = "loading")
			.animateFloat(
				1f,
				0.45f,
				infiniteRepeatable(tween(1_100), RepeatMode.Reverse, StartOffset(200)),
				label = "pulse",
			)
	Column(modifier.graphicsLayer { alpha = pulse }.clearAndSetSemantics { contentDescription = said }) {
		WIDTHS.forEachIndexed { index, width ->
			if (index > 0) RowLine()
			Row(
				Modifier.height(Sizes.spacingRow).padding(horizontal = Sizes.spacingInset),
				Arrangement.spacedBy(Sizes.spacingMid),
				Alignment.CenterVertically,
			) {
				Spacer(Modifier.size(Sizes.spacingTile).background(look.quiet, Shapes.mark))
				Box(Modifier.weight(1f)) {
					Spacer(Modifier.fillMaxWidth(width / 100f).height(7.dp).background(look.quietStrong, Shapes.round))
				}
			}
		}
	}
}

/** The line between two rows. It begins below the words, not below the picture. */
@Composable
fun RowLine(modifier: Modifier = Modifier) {
	Spacer(
		modifier
			.padding(start = Sizes.spacingInset + Sizes.spacingTile + Sizes.spacingMid, end = Sizes.spacingInset)
			.fillMaxWidth()
			.height(1.dp)
			.background(look.line),
	)
}
