package com.bittery.mobile.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.look

/** On or off, and it counts at once. The row around it is what somebody presses and what TalkBack reads. */
@Composable
fun Switch(isOn: Boolean, modifier: Modifier = Modifier) {
	val ground by animateColorAsState(if (isOn) look.main else look.lineStrong, tween(Sizes.durationFast), label = "ground")
	val at by animateDpAsState(if (isOn) 14.dp else 2.dp, tween(Sizes.durationFast, easing = Sizes.easeMove), label = "thumb")
	Box(modifier.size(width = 30.dp, height = 18.dp).background(ground, Shapes.round)) {
		Box(
			Modifier.offset { IntOffset(at.roundToPx(), 2.dp.roundToPx()) }
				.size(14.dp)
				.shadow(1.dp, Shapes.round)
				.background(Color.White, Shapes.round),
		)
	}
}
