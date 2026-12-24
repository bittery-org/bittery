package com.bittery.mobile.ui.items

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface

/** The ways into the list: all of it, the favourites, one Vault, one tag. */
@Composable
fun Filters(modifier: Modifier = Modifier) {
	Row(
		modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp).selectableGroup(),
		Arrangement.spacedBy(4.dp),
	) {
		Filter(stringResource(R.string.all), isChosen = true) {}
		Filter(stringResource(R.string.favorites), isChosen = false) {}
		Filter(stringResource(R.string.vault), isChosen = false, opens = true) {}
		Filter(stringResource(R.string.tag), isChosen = false, opens = true) {}
	}
}

@Composable
private fun Filter(text: String, isChosen: Boolean, opens: Boolean = false, onClick: () -> Unit) {
	val ink = if (isChosen) look.ink else look.inkSoft
	Row(
		Modifier.minimumInteractiveComponentSize()
			.then(if (isChosen) Modifier.surface(Shapes.round, look.key, look.shadowKey) else Modifier)
			.clip(Shapes.round)
			.selectable(isChosen, role = Role.Tab, onClick = onClick)
			.heightIn(min = 36.dp)
			.padding(horizontal = 12.dp),
		Arrangement.spacedBy(6.dp),
		Alignment.CenterVertically,
	) {
		Text(text, color = ink, maxLines = 1, style = if (isChosen) Type.small.medium else Type.small.quiet)
		if (opens) Sign(R.drawable.lucide_chevron_down, size = 14.dp, tint = ink)
	}
}
