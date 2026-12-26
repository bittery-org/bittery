package com.bittery.mobile.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** What is chosen now, in quiet words, and the way to something else. TalkBack reads [label]. */
@Composable
fun Opener(
	text: String,
	label: String,
	onOpen: () -> Unit,
	modifier: Modifier = Modifier,
	/** What is going on. A ring takes the place of the words meanwhile. */
	busy: String? = null,
	ink: Color = look.inkQuiet,
	writing: TextStyle = Type.small,
) {
	if (busy != null) return Box(modifier.size(48.dp).semantics { contentDescription = busy }, Alignment.Center) { Spinner() }
	Row(
		modifier.clip(Shapes.round)
			.clickable(onClick = onOpen)
			.clearAndSetSemantics {
				contentDescription = label
				role = Role.Button
				onClick { onOpen(); true }
			}
			.heightIn(min = 48.dp)
			.padding(horizontal = 12.dp),
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		Text(text, color = ink, style = writing)
		Sign(R.drawable.lucide_chevron_down, size = 14.dp, tint = ink)
	}
}

/** One of several that were chosen. Pressing it takes it away, and TalkBack says so with [label]. */
@Composable
fun Chosen(text: String, label: String, onRemove: () -> Unit, modifier: Modifier = Modifier, sign: @Composable () -> Unit = {}) {
	Row(
		modifier.padding(vertical = 4.dp)
			.surface(Shapes.round, look.quiet)
			.clip(Shapes.round)
			.clickable(onClick = onRemove)
			.clearAndSetSemantics {
				contentDescription = label
				role = Role.Button
				onClick { onRemove(); true }
			}
			.heightIn(min = 40.dp)
			.padding(horizontal = 14.dp),
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		sign()
		Text(text, style = Type.small)
		Sign(R.drawable.lucide_x, size = 14.dp, tint = look.inkQuiet)
	}
}
