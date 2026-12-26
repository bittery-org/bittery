package com.bittery.mobile.ui.root

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalResources
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.items.entry.EntryScreen
import com.bittery.mobile.ui.items.entry.EntryViewModel
import com.bittery.mobile.ui.items.entry.Saved
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.flow.firstOrNull

/**
 * A page keeps what somebody wrote also when its Item is gone. Only a journey takes it away, together with a
 * Vault that stays at home: nothing may tell then that something is missing.
 */
@Composable
fun LeavesWith(vaultId: String?, isTravelling: Boolean, ways: ItemPlacesProjection?, places: NavBackStack<NavKey>) {
	val isLeftBehind = isTravelling && vaultId != null && ways != null && ways.vaults.none { it.vaultId == vaultId }
	LaunchedEffect(isLeftBehind) { if (isLeftBehind) places.removeLastOrNull() }
}

/** The form of an Item. When it is saved, the Item itself is there again. */
@Composable
fun ItemForm(
	graph: AppGraph,
	account: AccountStatus,
	itemId: String?,
	vaultId: String?,
	ways: ItemPlacesProjection?,
	isTravelling: Boolean,
	places: NavBackStack<NavKey>,
	title: String = "",
	onNew: () -> Unit = {},
) {
	if (ways == null) return
	val messages = LocalMessages.current
	val words = LocalResources.current
	val writable = ways.vaults.filter(VaultProjection::isWritable)
	val into = writable.find { it.vaultId == vaultId } ?: writable.firstOrNull()
	val model = viewModel {
		EntryViewModel(graph.core, account.accountId, itemId, title, into?.vaultId, account.displayIdentity?.name.orEmpty(), words.configuration.locales[0])
	}
	DisposableEffect(model) {
		val keep = suspend { model.keep() }
		graph.presence.writers += keep
		onDispose { graph.presence.writers -= keep }
	}
	LeavesWith(model.listed?.vaultId, isTravelling, ways, places)
	LaunchedEffect(into?.vaultId) { into?.let { model.offerVault(it.vaultId) } }
	EntryScreen(model, ways, onNewVault = { name -> graph.vaultDeeds.make(account.accountId, name) }, onBack = { places.removeLastOrNull() }) { saved ->
		if (saved !is Saved.Problem && saved !is Saved.FilesMissing) places.removeLastOrNull()
		when (saved) {
			is Saved.Problem -> messages.say(Message(words.getString(saved.text), isProblem = true))
			is Saved.FilesMissing -> {
				val what = if (saved.count == 1) words.getString(R.string.files_left_title, saved.title) else words.getString(R.string.files_left_title_many, saved.title, saved.count.toString())
				messages.say(Message("$what. ${words.getString(saved.text)}", isProblem = true, about = setOf(account.accountId)))
			}
			is Saved.NotSaved -> {
				val files = if (saved.hadFiles) ". " + words.getString(R.string.form_kept_files) else ""
				messages.say(Message(words.getString(R.string.unsaved_status) + files, isProblem = true))
			}
			is Saved.Done -> {
				if (itemId == null) {
					onNew()
					places.open(Place.Item(saved.itemId))
				}
				messages.say(Message(if (itemId == null) words.getString(R.string.item_saved, saved.title) else words.getString(R.string.item_changes_saved)))
			}
		}
	}
}
