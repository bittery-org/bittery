package com.bittery.mobile.ui.items

import android.content.res.Resources
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemDuplicateGuard
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.WritableVaultProjection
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
	private val words: Resources,
) {
	fun trash(accountId: String, item: ListedItem) =
		tell(RuntimeRequest.TrashItem(accountId, item.itemId), words.getString(R.string.item_trashed, item.title)) {
			tell(RuntimeRequest.RestoreItem(accountId, item.itemId))
		}

	fun restore(accountId: String, item: ListedItem, vault: String) =
		tell(RuntimeRequest.RestoreItem(accountId, item.itemId), words.getString(R.string.item_restored, item.title, vault)) {
			tell(RuntimeRequest.TrashItem(accountId, item.itemId))
		}

	fun move(accountId: String, item: ListedItem, into: VaultProjection) =
		tell(RuntimeRequest.MoveItem(accountId, item.itemId, into.vaultId), words.getString(R.string.item_moved, item.title, into.name)) {
			tell(RuntimeRequest.MoveItem(accountId, item.itemId, item.vaultId))
		}

	/** It goes on when somebody looks at the other Account meanwhile. Only a Lock ends it. */
	fun moveToAccount(accountId: String, item: ListedItem, into: WritableVaultProjection, account: String) {
		messages.say(Message(words.getString(R.string.item_moving_to_account, item.title, account), stays = true))
		scope.launch {
			val outcome = core.request(RuntimeRequest.MoveItemToAccount(accountId, item.itemId, into.accountId, into.vaultId))
			messages.say(
				when (val code = (outcome as? RuntimeOutcome.Failed)?.value?.code) {
					null -> Message(words.getString(R.string.item_moved_to_account, item.title, into.name, account))
					// The lock page may be there by now, so this names nothing.
					RuntimeErrorCode.Cancelled -> Message(words.getString(R.string.item_move_interrupted), isProblem = true)
					else -> problem(code)
				},
			)
		}
	}

	fun duplicate(accountId: String, item: ListedItem, guard: ItemDuplicateGuard, onCopy: (itemId: String) -> Unit) {
		scope.launch {
			val title = words.getString(R.string.item_duplicate_title, item.title)
			when (val outcome = core.request(RuntimeRequest.DuplicateItem(accountId, guard, item.itemId, title))) {
				is RuntimeOutcome.Failed -> messages.say(problem(outcome.value.code))
				is RuntimeOutcome.Succeeded -> (outcome.value as? RuntimeResponse.Accepted)?.let { onCopy(it.itemId) }
			}
		}
	}

	/** Core has it at once, also without a connection. [undo] is there as long as the message is. */
	private fun tell(request: RuntimeRequest, done: String? = null, undo: () -> Unit = {}) {
		scope.launch {
			val code = (core.request(request) as? RuntimeOutcome.Failed)?.value?.code
			if (code != null) messages.say(problem(code))
			else if (done != null) messages.say(Message(done, action = R.string.undo, onAction = undo))
		}
	}

	private fun problem(code: RuntimeErrorCode) = Message(words.getString(code.text), isProblem = true)
}
