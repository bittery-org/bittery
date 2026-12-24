package com.bittery.mobile.ui.items

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** Something about one Item that has a page of its own, like its links. */
@Composable
fun ItemSubPage(item: ListedItem?, what: String, onBack: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
	Column(
		Modifier.fillMaxSize()
			.background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd)))
			.safeDrawingPadding()
			.imePadding()
			.verticalScroll(rememberScrollState())
			.padding(start = 20.dp, end = 20.dp, bottom = 20.dp),
		Arrangement.spacedBy(12.dp),
	) {
		Column {
			BackButton(onBack)
			if (item != null)
				Row(Modifier.padding(top = 4.dp, bottom = 6.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
					ItemTile(item, size = 48.dp)
					Column {
						Text(item.title.ifEmpty { stringResource(R.string.untitled) }, Modifier.semantics { heading() }, style = Type.title)
						Text(what, color = look.inkQuiet, style = Type.small)
					}
				}
		}
		if (item != null) content()
	}
}
