package com.bittery.mobile.ui.items

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import java.time.Duration
import java.time.OffsetDateTime
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** After this many days the Server deletes what is in the Trash. */
private const val KEPT_DAYS = 90L

/** How many days somebody still has to bring an Item back. */
fun daysLeft(deletedAt: String, now: OffsetDateTime = OffsetDateTime.now()): Int {
	val left = Duration.between(now, OffsetDateTime.parse(deletedAt).plusDays(KEPT_DAYS))
	// A day that has begun counts as a whole one.
	return (left.plusDays(1).minusNanos(1)).toDays().toInt().coerceAtLeast(0)
}

/** Deleted Items, until somebody brings them back, deletes them for good, or the Server does. */
class TrashViewModel(private val core: CoreClient, private val accountId: String) : ViewModel() {
	/** `null` until Core has answered. */
	val items: StateFlow<List<ListedItem>?> =
		core
			.observeOpen(ObservationRequest.ItemList(accountId, ItemPlace.Trash, null, 0))
			.map { list -> (list as RuntimeProjection.ItemList?)?.value?.sections?.flatMap { it.items } }
			.stateIn(viewModelScope, SharingStarted.Lazily, null)

	val isDeleting = MutableStateFlow(false)

	/** Answers with what went wrong. */
	suspend fun restore(itemId: String): RuntimeErrorCode? =
		(core.request(RuntimeRequest.RestoreItem(accountId, itemId)) as? RuntimeOutcome.Failed)?.value?.code

	/** Nobody can take this back. The first that fails ends it. */
	fun deleteForGood(items: List<ListedItem>, onEnd: (RuntimeErrorCode?) -> Unit) {
		isDeleting.value = true
		viewModelScope.launch {
			val failed = items.firstNotNullOfOrNull {
				(core.request(RuntimeRequest.PermanentlyDeleteItem(accountId, it.itemId)) as? RuntimeOutcome.Failed)?.value?.code
			}
			isDeleting.value = false
			onEnd(failed)
		}
	}
}
