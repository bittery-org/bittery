package com.bittery.mobile.ui.items

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.OfflineStatus
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.NothingHereYet
import com.bittery.mobile.ui.OfflineLine
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.LoadingRows
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.PaperRow
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.isWritable

@Composable
fun TrashScreen(model: TrashViewModel, offline: OfflineStatus?, vaults: List<VaultProjection>, onRestore: (ListedItem, vault: String) -> Unit) {
	val items by model.items.collectAsStateWithLifecycle()
	val messages = LocalMessages.current
	val words = LocalResources.current
	/** One of them, or all. */
	var doomed by remember { mutableStateOf<List<ListedItem>?>(null) }
	var isEmptying by remember { mutableStateOf(false) }
	val shown = items
	if (shown == null) return LoadingRows(Modifier.padding(16.dp).surface(Shapes.box, look.paper, look.shadowPaper))
	if (offline != null && offline.completeAt == null && shown.isEmpty()) return NothingHereYet()
	// Whoever may only read a Vault neither brings back nor deletes what is in it.
	val own = shown.filter { item -> vaults.find { it.vaultId == item.vaultId }?.isWritable == true }
	val kept = shown.size - own.size
	OfflineLine(offline)
	LazyColumn(Modifier.fillMaxSize(), contentPadding = aboveDock) {
		item(key = "title") {
			Row(Modifier.fillMaxWidth().padding(start = Sizes.spacingInset, top = 12.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
				Text(stringResource(R.string.trash), Modifier.weight(1f).semantics { heading() }, style = Type.title)
				if (own.isNotEmpty())
					Button(stringResource(R.string.trash_empty), {
						doomed = own
						isEmptying = true
					}, sign = R.drawable.lucide_trash_2)
			}
		}
		if (shown.isEmpty()) item(key = "nothing") { QuietPlace(R.drawable.lucide_trash_2, text = stringResource(R.string.trash_nothing)) }
		else
			item(key = "lead") {
				Text(
					stringResource(R.string.trash_lead),
					Modifier.padding(start = Sizes.spacingInset, bottom = 12.dp),
					color = look.inkSoft,
					style = Type.small,
				)
			}
		itemsIndexed(shown, key = { _, item -> item.itemId }) { index, item ->
			PaperRow(index == 0, index == shown.lastIndex, Modifier.animateItem()) {
				TrashRow(
					item,
					vaults.find { it.vaultId == item.vaultId },
					isOwn = item in own,
					onRestore = { onRestore(item, vaults.find { it.vaultId == item.vaultId }?.name.orEmpty()) },
					onDelete = {
						doomed = listOf(item)
						isEmptying = false
					},
				)
			}
		}
	}
	doomed?.let { items ->
		val isDeleting by model.isDeleting.collectAsStateWithLifecycle()
		val isAll = items.size > 1
		Question(
			if (isAll) stringResource(R.string.trash_empty_title) else stringResource(R.string.trash_delete_question, items.first().title),
			stringResource(R.string.delete_for_good),
			onConfirm = {
				model.deleteForGood(items) { problem ->
					doomed = null
					messages.say(
						if (problem != null) Message(words.getString(problem.text), isProblem = true)
						else if (!isAll) Message(words.getString(R.string.deleted_for_good))
						else if (kept > 0) Message(words.getString(R.string.trash_deleted_many, items.size.toString()))
						else Message(words.getString(R.string.trash_emptied)),
					)
				}
			},
			onLeave = { doomed = null },
			cancel = stringResource(R.string.cancel),
			text =
				listOfNotNull(
						if (isAll) stringResource(R.string.trash_empty_text, items.size) else stringResource(R.string.trash_delete_text),
						if (!isEmptying || kept == 0) null else if (kept == 1) stringResource(R.string.trash_kept_one) else stringResource(R.string.trash_kept, kept),
					)
					.joinToString(" "),
			isDangerous = true,
			busy = if (isDeleting) stringResource(R.string.trash_deleting) else null,
		)
	}
}

@Composable
private fun TrashRow(item: ListedItem, vault: VaultProjection?, isOwn: Boolean, onRestore: () -> Unit, onDelete: () -> Unit) {
	Row(
		Modifier.fillMaxWidth().heightIn(min = 72.dp).padding(start = Sizes.spacingInset, end = 4.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
		Alignment.CenterVertically,
	) {
		ItemTile(item)
		Column(Modifier.weight(1f).padding(vertical = 8.dp).semantics(mergeDescendants = true) {}) {
			Text(item.title.ifEmpty { stringResource(R.string.untitled) }, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.row.medium)
			if (vault != null) Text(vault.name, color = look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.small)
			Text(timeLeft(item), color = look.inkQuiet, style = Type.tiny)
		}
		if (!isOwn) return@Row
		val restore = stringResource(R.string.trash_restore_named, item.title)
		Button(stringResource(R.string.restore), onRestore, Modifier.semantics { contentDescription = restore }, ButtonKind.Quiet)
		SignButton(R.drawable.lucide_trash_2, stringResource(R.string.delete_for_good_named, item.title), onDelete, tint = look.inkQuiet)
	}
}

/** "12 days left", until the Server deletes it for good. */
@Composable
private fun timeLeft(item: ListedItem): String =
	when (val left = item.deletedAt?.let(::daysLeft) ?: 0) {
		0 -> stringResource(R.string.trash_left_none)
		1 -> stringResource(R.string.trash_left_day)
		else -> stringResource(R.string.trash_left_days, left)
	}

/** On the page of an Item that somebody finds in the Trash. */
@Composable
fun TrashBar(item: ListedItem, onRestore: (() -> Unit)?) {
	Row(
		Modifier.padding(bottom = 16.dp).fillMaxWidth().surface(Shapes.inner, look.quiet).padding(start = 16.dp, top = 8.dp, end = 8.dp, bottom = 8.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Sign(R.drawable.lucide_trash_2, tint = look.inkQuiet)
		Text("${stringResource(R.string.trash)}, ${timeLeft(item)}", Modifier.weight(1f), look.inkSoft, style = Type.small)
		if (onRestore != null) Button(stringResource(R.string.restore), onRestore)
	}
}
