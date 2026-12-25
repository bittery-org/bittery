package com.bittery.mobile.ui.items

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** What else somebody can do with an Item, for the few times that they need it. */
interface MoreActions {
	fun move()

	fun duplicate()

	fun showLinks()

	fun trash()
}

@Composable
fun MoreButton(item: ListedItem, canWrite: Boolean, actions: MoreActions) {
	var isOpen by remember { mutableStateOf(false) }
	SignButton(R.drawable.lucide_ellipsis, stringResource(R.string.item_more), { isOpen = true }, tint = look.ink)
	if (!isOpen) return
	fun leaving(action: () -> Unit) = {
		isOpen = false
		action()
	}
	BottomSheet({ isOpen = false }) {
		Text(item.title.ifEmpty { stringResource(R.string.untitled) }, Modifier.padding(start = 10.dp, bottom = 8.dp).semantics { heading() }, style = Type.lead)
		if (canWrite) {
			SheetEntry(R.drawable.lucide_folder_input, R.string.item_move, leaving(actions::move))
			SheetEntry(R.drawable.lucide_copy_plus, R.string.item_duplicate, leaving(actions::duplicate))
		}
		SheetEntry(R.drawable.lucide_link, R.string.item_share_history, leaving(actions::showLinks))
		if (canWrite) SheetEntry(R.drawable.lucide_trash_2, R.string.item_delete, leaving(actions::trash), look.dangerInk)
	}
}
