package com.bittery.mobile.ui.items

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.platform.SECRET_STAYS
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.strong
import com.bittery.mobile.ui.theme.tabular
import kotlinx.coroutines.delay

/** From here on the colour says that the code will not last until it is typed. */
private const val LATE = 5

/** The code in two halves. TalkBack reads it digit by digit. */
@Composable
fun CodeText(code: OneTimeCode?, style: TextStyle) {
	if (code == null) return Box(Modifier.height(28.dp)) {}
	val value = code.value ?: return Text(stringResource(R.string.item_code_broken), color = look.inkSoft)
	val said = value.toList().joinToString(" ")
	Text(
		value.chunked((value.length + 1) / 2).joinToString(" "),
		Modifier.semantics { contentDescription = said },
		style = style.strong.tabular,
	)
}

/** How long a code is still good. TalkBack hears it on this place, in steps, so that nothing counts along. */
@Composable
fun CodeRing(code: OneTimeCode) {
	val isLate = code.secondsLeft <= LATE
	val color = if (isLate) look.symbol else look.inkQuiet
	val ground = look.lineStrong
	val part by animateFloatAsState(code.secondsLeft / code.period.toFloat(), tween(1_000, easing = LinearEasing), label = "ring")
	val said = stringResource(R.string.item_code_valid, if (isLate) LATE else (code.secondsLeft + 9) / 10 * 10)
	Row(Modifier.clearAndSetSemantics { contentDescription = said }, Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
		Canvas(Modifier.size(14.dp)) {
			val stroke = Stroke(2.dp.toPx())
			val inset = 2.dp.toPx()
			val side = Size(size.width - 2 * inset, size.height - 2 * inset)
			drawArc(ground, 0f, 360f, false, Offset(inset, inset), side, style = stroke)
			drawArc(color, -90f, 360 * part, false, Offset(inset, inset), side, style = stroke)
		}
		Text(
			stringResource(if (isLate) R.string.item_code_new_in else R.string.item_code_left, code.secondsLeft),
			color = color,
			style = Type.small.tabular,
		)
	}
}

/** How long a secret stays on the clipboard, in words. */
@Composable
fun CopiedFor(copied: Copied) {
	val atFirst = copied.secondsLeft() ?: return
	var seconds by remember(copied) { mutableIntStateOf(atFirst) }
	LaunchedEffect(copied) {
		while (seconds > 0) {
			delay(500)
			seconds = copied.secondsLeft() ?: 0
		}
	}
	Text(stringResource(R.string.item_copied_for, seconds), color = look.inkSoft, style = Type.tiny.tabular)
}

/** The same as a line that runs empty. */
@Composable
fun RunsEmpty(copied: Copied, modifier: Modifier = Modifier) {
	val left = copied.secondsLeft() ?: return
	var target by remember(copied) { mutableFloatStateOf(left / SECRET_STAYS.inWholeSeconds.toFloat()) }
	val part by animateFloatAsState(target, tween(left * 1_000, easing = LinearEasing), label = "clipboard")
	LaunchedEffect(copied) { target = 0f }
	Box(modifier.fillMaxWidth()) { Box(Modifier.fillMaxWidth(part).height(2.dp).background(look.brand)) }
}
