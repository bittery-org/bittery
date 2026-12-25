package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium

/** One of the things that somebody has to know before they answer. */
@Composable
fun Point(@DrawableRes sign: Int, title: String, text: String) {
	Row(Modifier.padding(bottom = 14.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(12.dp)) {
		Sign(sign, Modifier.padding(top = 3.dp), 16.dp, look.inkQuiet)
		Column {
			Text(title, style = Type.row.medium)
			Text(text, color = look.inkSoft, style = Type.small)
		}
	}
}
