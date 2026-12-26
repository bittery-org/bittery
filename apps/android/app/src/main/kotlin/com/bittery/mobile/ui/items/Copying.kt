package com.bittery.mobile.ui.items

import android.os.SystemClock
import androidx.annotation.StringRes
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.platform.Clipboard
import com.bittery.mobile.platform.Copied
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** Whoever has copied one step often wants the next one. It is a little brighter for this long. */
private const val NEXT_STEP_MS = 180_000L

data class NextStep(val itemId: String, val step: ItemStep)

/** One place for each step of an Item. A list and the open Item show the same copy. */
fun placeOf(itemId: String, name: String) = "$itemId:$name"

fun placeOf(itemId: String, step: ItemStep) = placeOf(itemId, step.name)

/** What a person copies from an Item, and what probably comes next. */
class Copying(private val core: CoreClient, private val clipboard: Clipboard, private val scope: CoroutineScope) {
	val copied: StateFlow<Copied?> = clipboard.copied
	val next = MutableStateFlow<NextStep?>(null)
	private var forgetting: Job? = null

	/** Answers with what went wrong. */
	suspend fun copyStep(accountId: String, item: ListedItem, step: ItemStep): RuntimeErrorCode? {
		val request =
			if (step == ItemStep.Code) RuntimeRequest.ItemTotp(accountId, item.itemId)
			else RuntimeRequest.ReadItemValue(accountId, item.itemId, step)
		val answer =
			when (val outcome = core.request(request)) {
				is RuntimeOutcome.Failed -> return outcome.value.code
				is RuntimeOutcome.Succeeded -> outcome.value
			}
		val text = (answer as? RuntimeResponse.ItemTotp)?.code ?: (answer as RuntimeResponse.ItemValueRead).value
		copyValue(accountId, item.itemId, placeOf(item.itemId, step), text, step.isSecret)
		val following = item.steps.getOrNull(item.steps.indexOf(step) + 1)
		expect(following?.let { NextStep(item.itemId, it) })
		return null
	}

	/** Copies any other value of an Item. */
	fun copyValue(accountId: String, itemId: String, place: String, text: String, isSecret: Boolean) {
		clipboard.copy(place, text, isSecret)
		noteUse(accountId, itemId)
	}

	/** A link opens an Item for whoever has it, so it leaves the clipboard again like a password. */
	fun copyLink(place: String, text: String) = clipboard.copy(place, text, isSecret = true)

	/** Also when somebody only opens the website. */
	fun noteUse(accountId: String, itemId: String) {
		scope.launch { core.request(RuntimeRequest.NoteItemUsed(accountId, itemId)) }
	}

	private fun expect(step: NextStep?) {
		next.value = step
		forgetting?.cancel()
		forgetting = scope.launch {
			delay(NEXT_STEP_MS)
			next.value = null
		}
	}
}

fun Copied.secondsLeft() = until?.let { ((it - SystemClock.elapsedRealtime() + 999) / 1_000).coerceAtLeast(0).toInt() }

val ItemStep.isSecret
	get() =
		when (this) {
			ItemStep.Password, ItemStep.Code, ItemStep.Number, ItemStep.Cvv, ItemStep.Note -> true
			ItemStep.Address, ItemStep.Username, ItemStep.Expiry, ItemStep.PostalAddress -> false
		}

@get:StringRes
val ItemStep.label
	get() =
		when (this) {
			ItemStep.Address -> R.string.item_step_address
			ItemStep.Username -> R.string.item_step_username
			ItemStep.Password -> R.string.item_step_password
			ItemStep.Code -> R.string.item_step_code
			ItemStep.Number -> R.string.item_step_number
			ItemStep.Expiry -> R.string.item_step_expiry
			ItemStep.Cvv -> R.string.item_step_cvv
			ItemStep.Note -> R.string.item_step_note
			ItemStep.PostalAddress -> R.string.item_step_postal_address
		}
