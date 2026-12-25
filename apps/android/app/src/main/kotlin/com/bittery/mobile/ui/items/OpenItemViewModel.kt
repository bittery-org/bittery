package com.bittery.mobile.ui.items

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn

private const val USUAL_PERIOD = 30

sealed interface OpenItem {
	data object Loading : OpenItem

	/** It is deleted, or somebody may not see it any more. */
	data object Gone : OpenItem

	class Shown(val item: OpenedItem) : OpenItem
}

/** The code of this moment. Without a [value] the key for it is broken. */
data class OneTimeCode(val value: String?, val secondsLeft: Int, val period: Int)

/** Which of the hidden values somebody looks at, each by a name of its own. */
class Shown {
	private var names by mutableStateOf(emptySet<String>())

	operator fun contains(name: String) = name in names

	fun toggle(name: String) {
		names = if (name in names) names - name else names + name
	}
}

/** The one Item that is open. Nobody else in the app holds its secrets, and they go with the page. */
@OptIn(ExperimentalCoroutinesApi::class)
class OpenItemViewModel(
	private val core: CoreClient,
	private val accountId: String,
	private val itemId: String,
	private val now: () -> Long = System::currentTimeMillis,
) : ViewModel() {
	val item: StateFlow<OpenItem> =
		core
			.observeOpen(ObservationRequest.OpenItem(accountId, itemId))
			.map { projection ->
				if (projection == null) return@map OpenItem.Loading
				(projection as RuntimeProjection.OpenItem).value.item?.let(OpenItem::Shown) ?: OpenItem.Gone
			}
			.stateIn(viewModelScope, SharingStarted.Lazily, OpenItem.Loading)

	/** Only while somebody looks at it. */
	val code: StateFlow<OneTimeCode?> =
		item
			.map { shown -> (shown as? OpenItem.Shown)?.item?.content?.takeIf(ItemProjection::hasTotp)?.period }
			.distinctUntilChanged()
			.flatMapLatest { period -> if (period == null) flowOf(null) else codes(period) }
			.stateIn(viewModelScope, SharingStarted.WhileSubscribed(), null)

	/** Whether the secrets of this Item can be read. The next one starts hidden again. */
	val shown = Shown()

	private fun codes(period: Int) = flow {
		var value: String? = null
		var madeIn = -1L
		while (true) {
			val seconds = now() / 1_000
			if (seconds / period != madeIn) {
				value = readCode()
				madeIn = seconds / period
			}
			emit(OneTimeCode(value, period - (seconds % period).toInt(), period))
			delay(1_000 - now() % 1_000)
		}
	}

	private suspend fun readCode(): String? {
		val answer = core.request(RuntimeRequest.ItemTotp(accountId, itemId)) as? RuntimeOutcome.Succeeded
		return (answer?.value as? RuntimeResponse.ItemTotp)?.code
	}

	/** The file that is on its way to where somebody wants it. */
	val busyFile = MutableStateFlow<String?>(null)

	/** Writes the opened file into [file], and answers with what went wrong. */
	suspend fun download(attachmentId: String, file: Int): RuntimeErrorCode? = whileBusy(attachmentId) {
		(core.request(RuntimeRequest.DownloadAttachment(accountId, attachmentId), file) as? RuntimeOutcome.Failed)?.value?.code
	}

	suspend fun <T> whileBusy(attachmentId: String, work: suspend () -> T): T {
		busyFile.value = attachmentId
		try {
			return work()
		} finally {
			busyFile.value = null
		}
	}

	/** Answers with what went wrong. */
	suspend fun forgetApp(packageName: String): RuntimeErrorCode? =
		(core.request(RuntimeRequest.ForgetLoginApp(accountId, itemId, packageName)) as? RuntimeOutcome.Failed)?.value?.code

	/** Answers with what went wrong. */
	suspend fun setFavorite(isFavorite: Boolean): RuntimeErrorCode? =
		(core.request(RuntimeRequest.SetItemFavorite(accountId, isFavorite, itemId)) as? RuntimeOutcome.Failed)?.value?.code
}

private val ItemProjection.period: Int
	get() {
		val period =
			when (val data = data) {
				is PublicItemDraft.Login -> data.data.totpPeriod
				is PublicItemDraft.Authenticator -> data.data.totpPeriod
				is PublicItemDraft.Identity -> data.data.totpPeriod
				is PublicItemDraft.CreditCard, is PublicItemDraft.SecureNote -> null
			}
		return period?.toInt()?.takeIf { it > 0 } ?: USUAL_PERIOD
	}
