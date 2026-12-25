package com.bittery.mobile.ui.items

import androidx.compose.runtime.mutableStateListOf
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemDuplicateGuard
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VersionToKeep
import com.bittery.mobile.core.protocol.WritableVaultProjection
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.text
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * What somebody does with a whole Item. It lives above the pages: the one of an Item is gone as soon as the
 * Item is, and the answer still has to reach somebody.
 */
class ItemDeeds(
	private val core: CoreClient,
	private val scope: CoroutineScope,
	private val messages: Messages,
	private val words: Words,
) {
	private val busy = mutableStateListOf<String>()

	/** Whether somebody has just decided about this change, or about everything that this Account has newer here. */
	fun isBusy(id: String) = id in busy

	/** The question is about the Item as [content] shows it. */
	fun chooseVersion(accountId: String, content: ItemProjection, keep: VersionToKeep) {
		val version = content.ownVersion ?: return
		val guard = content.editGuard ?: return
		decide(accountId, version.operationId, RuntimeRequest.ChooseVersion(accountId = accountId, guard = guard, keep = keep, operationId = version.operationId)) { answer ->
			words.get(
				when {
					answer !is RuntimeResponse.VersionChosen -> R.string.version_changed_again
					"password" !in version.differs -> R.string.version_chosen
					keep == VersionToKeep.Own -> R.string.version_own_counts
					else -> R.string.version_theirs_counts
				},
			)
		}
	}

	/** Keeps what somebody wrote, as a new Item. */
	fun saveUnsaved(accountId: String, operationId: String, vaultId: String) =
		decide(accountId, operationId, RuntimeRequest.SaveUnsavedChange(accountId = accountId, operationId = operationId, vaultId = vaultId)) { words.get(R.string.unsaved_toast_saved) }

	/** Saves everything again that the Server has lost. [vaultId] is for what has no Vault of its own any more. */
	fun saveNewer(accountId: String, vaultId: String? = null, onAnswer: (isLeft: Boolean) -> Unit) =
		decide(accountId, accountId, RuntimeRequest.SaveNewerItems(accountId = accountId, vaultId = vaultId)) { answer ->
			val (left, saved) = answer as RuntimeResponse.NewerItemsSaved
			onAnswer(left > 0)
			when (saved) {
				0L -> null
				1L -> words.get(R.string.newer_toast_saved)
				else -> words.get(R.string.newer_toast_saved_plural, saved)
			}
		}

	fun dismissUnsaved(accountId: String, operationId: String) = decide(accountId, operationId, RuntimeRequest.DismissUnsavedChange(accountId, operationId)) { null }

	/** The change leaves the page before the answer is there, and the buttons with it. */
	private fun decide(accountId: String, operationId: String, request: RuntimeRequest, done: (RuntimeResponse) -> String?) {
		if (isBusy(operationId)) return
		busy += operationId
		scope.launch {
			try {
				when (val outcome = core.request(request)) {
					is RuntimeOutcome.Failed -> if (outcome.value.code != RuntimeErrorCode.Cancelled) messages.say(problem(outcome.value.code))
					is RuntimeOutcome.Succeeded -> done(outcome.value)?.let { messages.say(Message(it, about = setOf(accountId))) }
				}
			} finally {
				busy -= operationId
			}
		}
	}

	fun trash(accountId: String, item: ListedItem) =
		tell(accountId, RuntimeRequest.TrashItem(accountId, item.itemId), words.get(R.string.item_trashed, item.title)) {
			tell(accountId, RuntimeRequest.RestoreItem(accountId, item.itemId))
		}

	fun restore(accountId: String, item: ListedItem, vault: String) =
		tell(accountId, RuntimeRequest.RestoreItem(accountId, item.itemId), words.get(R.string.item_restored, item.title, vault)) {
			tell(accountId, RuntimeRequest.TrashItem(accountId, item.itemId))
		}

	fun move(accountId: String, item: ListedItem, into: VaultProjection) =
		tell(accountId, RuntimeRequest.MoveItem(accountId, item.itemId, into.vaultId), words.get(R.string.item_moved, item.title, into.name)) {
			tell(accountId, RuntimeRequest.MoveItem(accountId, item.itemId, item.vaultId))
		}

	/** It goes on when somebody looks at the other Account meanwhile. Only a Lock ends it. */
	fun moveToAccount(accountId: String, item: ListedItem, into: WritableVaultProjection, account: String) {
		val about = setOf(accountId, into.accountId)
		messages.say(Message(words.get(R.string.item_moving_to_account, item.title, account), stays = true, about = about))
		scope.launch {
			val outcome = core.request(RuntimeRequest.MoveItemToAccount(accountId, item.itemId, into.accountId, into.vaultId))
			messages.say(
				when (val code = (outcome as? RuntimeOutcome.Failed)?.value?.code) {
					null -> Message(words.get(R.string.item_moved_to_account, item.title, into.name, account), about = about)
					RuntimeErrorCode.Cancelled -> Message(words.get(R.string.item_move_interrupted), isProblem = true)
					else -> problem(code)
				},
			)
		}
	}

	fun duplicate(accountId: String, item: ListedItem, guard: ItemDuplicateGuard, onCopy: (itemId: String) -> Unit) {
		scope.launch {
			val title = words.get(R.string.item_duplicate_title, item.title)
			when (val outcome = core.request(RuntimeRequest.DuplicateItem(accountId, guard, item.itemId, title))) {
				is RuntimeOutcome.Failed -> messages.say(problem(outcome.value.code))
				is RuntimeOutcome.Succeeded -> (outcome.value as? RuntimeResponse.Accepted)?.let { onCopy(it.itemId) }
			}
		}
	}

	/** Core has it at once, also without a connection. [undo] is there as long as the message is. */
	private fun tell(accountId: String, request: RuntimeRequest, done: String? = null, undo: () -> Unit = {}) {
		scope.launch {
			val code = (core.request(request) as? RuntimeOutcome.Failed)?.value?.code
			if (code != null) messages.say(problem(code))
			else if (done != null) messages.say(Message(done, action = R.string.undo, about = setOf(accountId), onAction = undo))
		}
	}

	private fun problem(code: RuntimeErrorCode) = Message(words.get(code.text), isProblem = true)
}
