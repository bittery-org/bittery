package com.bittery.mobile.ui.components

import androidx.compose.animation.EnterExitState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.unit.IntOffset
import androidx.navigation3.runtime.NavEntryDecorator
import androidx.navigation3.ui.LocalNavAnimatedContentScope

/** Farther than any screen is wide, in pixels. */
private const val FAR_AWAY = 100_000

/**
 * For every `NavDisplay`. Whoever goes back sees the page before at once, but the one that they left lies above it
 * until it has faded, and would take each touch. So it moves out of reach, and is only drawn where it was.
 */
@Composable
fun <T : Any> rememberLeavingPageDecorator(): NavEntryDecorator<T> = remember {
	NavEntryDecorator { page ->
		val isLeaving = LocalNavAnimatedContentScope.current.transition.targetState == EnterExitState.PostExit
		Box(if (isLeaving) Modifier.outOfReach() else Modifier, propagateMinConstraints = true) { page.Content() }
	}
}

private fun Modifier.outOfReach() =
	drawWithContent { translate(left = -FAR_AWAY.toFloat()) { this@drawWithContent.drawContent() } }.absoluteOffset { IntOffset(FAR_AWAY, 0) }
