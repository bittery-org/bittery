package com.bittery.mobile.autofill

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Parcelable
import android.view.autofill.AutofillId
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

private const val TASK = "com.bittery.mobile.TASK"
private const val IDS = "com.bittery.mobile.IDS"

@Serializable
data class ChosenLogin(val accountId: String, val itemId: String)

/** What a line of Bittery below a field does when somebody touches it. */
@Serializable
sealed interface FillTask {
	@Serializable
	data class Fill(val login: ChosenLogin) : FillTask

	/** Opens the page of Bittery, behind the lock. */
	@Serializable
	data object Choose : FillTask

	@Serializable
	data class NewPassword(val accountId: String) : FillTask
}

/** For whom it is, and into which fields it goes. It has no secret. */
class FillOrder(val screen: Screen, val fields: List<Pair<AutofillId, FieldUse>>, val task: FillTask) {
	val uses
		get() = fields.map { it.second }.toSet()
}

@Serializable
private class Written(val screen: Screen, val uses: List<FieldUse>, val task: FillTask)

private val numbers = AtomicInteger()

/**
 * Android starts it for a result, from the other app. So that app gets no more than this one answer: it can change
 * nothing in the intent, and what fills in without another choice works once.
 */
fun Context.pendingFill(order: FillOrder): PendingIntent {
	val written = Json.encodeToString(Written(order.screen, order.fields.map { it.second }, order.task))
	val intent = Intent(this, FillActivity::class.java).putExtra(TASK, written).putParcelableArrayListExtra(IDS, ArrayList(order.fields.map { it.first }))
	val once = if (order.task == FillTask.Choose) 0 else PendingIntent.FLAG_ONE_SHOT
	return PendingIntent.getActivity(this, nextNumber(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_CANCEL_CURRENT or once)
}

/** Two intents with the same number would be the same one for Android. */
fun nextNumber() = numbers.incrementAndGet()

fun Intent.fillOrder(): FillOrder? {
	val written = getStringExtra(TASK)?.let { Json.decodeFromString<Written>(it) } ?: return null
	return FillOrder(written.screen, parcelables<AutofillId>(IDS).zip(written.uses), written.task)
}

@Suppress("DEPRECATION")
private inline fun <reified T : Parcelable> Intent.parcelables(name: String): List<T> =
	if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) getParcelableArrayListExtra(name, T::class.java).orEmpty()
	else getParcelableArrayListExtra<T>(name).orEmpty()
