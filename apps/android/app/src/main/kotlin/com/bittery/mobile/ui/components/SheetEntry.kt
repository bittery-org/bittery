package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look

/** One thing that somebody can do, in a sheet of several. */
@Composable
fun SheetEntry(@DrawableRes sign: Int, @StringRes text: Int, onClick: () -> Unit, ink: Color = Color.Unspecified) = SheetEntry(sign, stringResource(text), onClick, ink)

@Composable
fun SheetEntry(@DrawableRes sign: Int, text: String, onClick: () -> Unit, ink: Color = Color.Unspecified) {
	Row(
		Modifier.fillMaxWidth()
			.clip(Shapes.inner)
			.clickable(role = Role.Button, onClick = onClick)
			.heightIn(min = 48.dp)
			.padding(horizontal = 10.dp, vertical = 6.dp),
		Arrangement.spacedBy(14.dp),
		Alignment.CenterVertically,
	) {
		Sign(sign, tint = ink.takeOrElse { look.inkSoft })
		Text(text, color = ink)
	}
}
