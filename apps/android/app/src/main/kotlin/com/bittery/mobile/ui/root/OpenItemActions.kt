package com.bittery.mobile.ui.root

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.SaveWhere
import com.bittery.mobile.platform.save
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.items.Copying
import com.bittery.mobile.ui.items.ItemActions
import com.bittery.mobile.ui.items.ItemDeeds
import com.bittery.mobile.ui.items.MoreActions
import com.bittery.mobile.ui.items.OpenItem
import com.bittery.mobile.ui.items.OpenItemViewModel
import com.bittery.mobile.ui.items.RowCopies
import com.bittery.mobile.ui.items.TrashBar
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.items.isSecret
import com.bittery.mobile.ui.items.placeOf
import com.bittery.mobile.ui.items.unsaved.UnsavedBar
import com.bittery.mobile.ui.items.unsaved.VersionQuestion
import com.bittery.mobile.ui.sharing.ItemLinks
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.launch

fun moreActions(deeds: ItemDeeds, accountId: String, model: OpenItemViewModel, places: NavBackStack<NavKey>, onMove: (ListedItem) -> Unit) =
	object : MoreActions {
		private val item get() = (model.item.value as? OpenItem.Shown)?.item

		override fun move() = item?.listed?.let(onMove) ?: Unit

		override fun duplicate() {
			val from = item ?: return
			deeds.duplicate(accountId, from.listed, from.content.duplicateSourceGuard ?: return) { places.open(Place.Item(it)) }
		}

		override fun showLinks() {
			places.open(Place.ItemLinks(item?.listed?.itemId ?: return))
		}

		override fun trash() {
			deeds.trash(accountId, item?.listed ?: return)
			places.removeLastOrNull()
		}
	}

/** Says what went wrong, in the words of the app. */
@Composable
private fun sayProblem(): (RuntimeErrorCode) -> Unit {
	val messages = LocalMessages.current
	val words = LocalResources.current
	return { problem -> messages.say(Message(words.getString(problem.text), isProblem = true)) }
}

@Composable
fun rowCopies(copying: Copying, accountId: String): RowCopies {
	val copied by copying.copied.collectAsStateWithLifecycle()
	val next by copying.next.collectAsStateWithLifecycle()
	val scope = rememberCoroutineScope()
	val haptics = LocalHapticFeedback.current
	val say = sayProblem()
	return RowCopies(copied, next) { item, step ->
		scope.launch {
			val problem = copying.copyStep(accountId, item, step)
			if (problem != null) say(problem) else haptics.performHapticFeedback(HapticFeedbackType.Confirm)
		}
	}
}

@Composable
fun itemActions(graph: AppGraph, accountId: String, model: OpenItemViewModel, vaults: List<VaultProjection>, onUnsaved: () -> Unit, onTag: (String) -> Unit): ItemActions {
	val (copying, openedFiles) = graph.copying to graph.openedFiles
	val rows = rowCopies(copying, accountId)
	val scope = rememberCoroutineScope()
	val haptics = LocalHapticFeedback.current
	val browser = LocalUriHandler.current
	val say = sayProblem()
	val messages = LocalMessages.current
	val words = LocalResources.current
	val files = LocalContext.current.contentResolver
	val busyFile by model.busyFile.collectAsStateWithLifecycle()
	// The app may have to begin anew while somebody chooses the place.
	var wantedFile by rememberSaveable { mutableStateOf<String?>(null) }
	val saveFile = rememberLauncherForActivityResult(SaveWhere) { place ->
		val file = wantedFile
		if (place != null && file != null)
			scope.launch { files.save(place) { model.download(file, it) }?.let(say) ?: messages.say(Message(words.getString(R.string.mobile_file_saved))) }
	}
	return ItemActions(
		rows.copied,
		rows.next,
		onCopyStep = { item, step -> rows.onCopy(item.listed, step) },
		onCopyValue = { item, value ->
			val itemId = item.listed.itemId
			copying.copyValue(accountId, itemId, placeOf(itemId, value.label), value.text, value.isSecret)
			haptics.performHapticFeedback(HapticFeedbackType.Confirm)
		},
		onForgetApp = { app -> scope.launch { model.forgetApp(app.packageName)?.let(say) } },
		onFavorite = { item -> scope.launch { model.setFavorite(!item.listed.favorite)?.let(say) } },
		onWebsite = { item ->
			copying.noteUse(accountId, item.listed.itemId)
			item.address?.let(browser::openUri)
		},
		onTag = onTag,
		busyFile = busyFile,
		onOpenFile = { file ->
			scope.launch {
				val noApp = { messages.say(Message(words.getString(R.string.mobile_no_app_for_file), isProblem = true)) }
				model.whileBusy(file.attachmentId) { openedFiles.open(file, noApp) }?.let(say)
			}
		},
		onSaveFile = {
			wantedFile = it.attachmentId
			saveFile.launch(it)
		},
		decision = { item ->
			if (item.listed.deletedAt != null) {
				val vault = vaults.find { it.vaultId == item.listed.vaultId }
				TrashBar(item.listed, if (vault?.isWritable == true) ({ graph.deeds.restore(accountId, item.listed, vault.name) }) else null)
			}
			item.content.unsaved?.let { UnsavedBar(it, accountId, vaults, graph.deeds, onUnsaved) }
			VersionQuestion(item, accountId, graph.deeds, VERSIONS in model.shown, { model.shown.toggle(VERSIONS) }, rows.copied) { value, place ->
				copying.copyValue(accountId, item.listed.itemId, place, value.text, value.isSecret)
				haptics.performHapticFeedback(HapticFeedbackType.Confirm)
			}
		},
	)
}

/** The secrets of both versions are shown together. */
private const val VERSIONS = "versions"
