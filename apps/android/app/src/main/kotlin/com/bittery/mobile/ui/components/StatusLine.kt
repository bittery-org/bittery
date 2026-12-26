package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** One quiet line above a list, for what somebody only has to know. It never blocks reading. */
@Composable
fun StatusLine(@DrawableRes sign: Int, text: AnnotatedString, modifier: Modifier = Modifier) {
	Row(
		modifier
			.padding(start = Sizes.spacingInset, top = 6.dp, end = Sizes.spacingInset, bottom = 4.dp)
			.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		Sign(sign, size = 16.dp, tint = look.inkSoft)
		Text(text, color = look.inkSoft, style = Type.small)
	}
}
