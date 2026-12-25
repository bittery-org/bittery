package com.bittery.mobile.ui.team

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look

/** A button of one line, and what it opens below it. */
@Composable
fun Unfolding(summary: String, content: @Composable ColumnScope.() -> Unit) {
	var isOpen by remember { mutableStateOf(false) }
	val state = stringResource(if (isOpen) R.string.mobile_unfolded else R.string.mobile_folded)
	Column {
		Row(
			Modifier.clip(Shapes.inner).clickable(role = Role.Button) { isOpen = !isOpen }.semantics { stateDescription = state }.heightIn(min = 48.dp),
			Arrangement.spacedBy(6.dp),
			Alignment.CenterVertically,
		) {
			Text(summary, Modifier.weight(1f, fill = false), look.inkSoft)
			Sign(if (isOpen) R.drawable.lucide_chevron_up else R.drawable.lucide_chevron_down, size = 14.dp, tint = look.inkQuiet)
		}
		if (isOpen) content()
	}
}

/** One quiet line with a name that says enough for most, and opens if there is more. */
@Composable
fun Foldable(name: String, summary: String, content: (@Composable ColumnScope.() -> Unit)?) =
	NameAbove(name) {
		if (content != null) Unfolding(summary, content)
		else Text(summary, Modifier.padding(vertical = 10.dp), look.inkQuiet)
	}
