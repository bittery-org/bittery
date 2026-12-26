package com.bittery.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import kotlin.math.roundToInt

/** A whole number between two others. It counts while somebody drags. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NumberSlider(
	value: Int,
	range: IntRange,
	onChange: (Int) -> Unit,
	label: String,
	/** What TalkBack says instead of a share in percent. */
	word: String,
	modifier: Modifier = Modifier,
) {
	val state =
		remember(range) { SliderState(value.toFloat(), range.last - range.first - 1, trackRange = range.first.toFloat()..range.last.toFloat()) }
	LaunchedEffect(value) { if (state.value.roundToInt() != value) state.value = value.toFloat() }
	Slider(
		state,
		{ next ->
			state.value = next
			if (next.roundToInt() != value) onChange(next.roundToInt())
		},
		modifier.semantics {
			contentDescription = label
			stateDescription = word
		},
		thumb = { Box(Modifier.size(20.dp).surface(Shapes.round, look.lift, look.shadowKey)) },
		track = {
			val part = (state.value - range.first) / (range.last - range.first)
			Box(Modifier.fillMaxWidth().height(4.dp).background(look.lineStrong, Shapes.round)) {
				Box(Modifier.fillMaxWidth(part).height(4.dp).background(look.main, Shapes.round))
			}
		},
	)
}
