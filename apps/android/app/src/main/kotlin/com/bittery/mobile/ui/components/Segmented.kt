package com.bittery.mobile.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface

/** So few possibilities that all of them stand beside each other. It counts at once. */
@Composable
fun <T> Segmented(choices: List<Pair<T, String>>, chosen: T?, onChoose: (T) -> Unit, modifier: Modifier = Modifier) {
	Row(modifier.fillMaxWidth().surface(Shapes.round, look.well, look.shadowWell).padding(3.dp).selectableGroup()) {
		for ((value, label) in choices) {
			val isChosen = value == chosen
			Box(
				Modifier.weight(1f)
					.then(if (isChosen) Modifier.surface(Shapes.round, look.key, look.shadowKey) else Modifier)
					.clip(Shapes.round)
					.selectable(isChosen, role = Role.RadioButton) { onChoose(value) }
					.heightIn(min = 42.dp)
					.padding(horizontal = 4.dp),
				Alignment.Center,
			) {
				Text(
					label,
					color = if (isChosen) look.ink else look.inkSoft,
					style = (if (isChosen) Type.small.medium else Type.small.quiet).copy(textAlign = TextAlign.Center),
				)
			}
		}
	}
}
