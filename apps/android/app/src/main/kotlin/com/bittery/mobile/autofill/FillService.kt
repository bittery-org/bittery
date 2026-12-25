package com.bittery.mobile.autofill

import android.content.Context
import android.content.Intent
import android.os.CancellationSignal
import android.service.autofill.AutofillService
import android.service.autofill.FillCallback
import android.service.autofill.FillContext
import android.service.autofill.FillRequest
import android.service.autofill.FillResponse
import android.service.autofill.SaveCallback
import android.service.autofill.SaveRequest
import android.view.autofill.AutofillId
import android.view.inputmethod.InlineSuggestionsRequest
import com.bittery.mobile.AppGraph
import com.bittery.mobile.BitteryApp
import com.bittery.mobile.active
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.WhatToSave
import com.bittery.mobile.platform.inOwnLanguage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Android asks it for each form in another app. It decides nothing by itself: Core knows what belongs to whom. */
class FillService : AutofillService() {
	private val graph
		get() = (application as BitteryApp).graph

	override fun onFillRequest(request: FillRequest, cancellation: CancellationSignal, callback: FillCallback) {
		val context = request.fillContexts.last()
		val job = graph.scope.launch { callback.onSuccess(orElse(null) { answer(context, request.inlineSuggestionsRequest) }) }
		cancellation.setOnCancelListener(job::cancel)
	}

	private suspend fun answer(context: FillContext, keyboard: InlineSuggestionsRequest?): FillResponse? {
		val page = askedPage(context.structure, context.focusedId) ?: return null
		if (page.screen.packageName == packageName) return null
		return graph.linesFor(this, page.screen, page.fields.map { it.id to it.use }, keyboard)
	}

	override fun onSaveRequest(request: SaveRequest, callback: SaveCallback) {
		graph.scope.launch {
			val typed = orElse(null) { typedIn(request.fillContexts) } ?: return@launch callback.onSuccess()
			graph.core.answer(RuntimeRequest.RecheckDevice)
			if (graph.logins.whatToSave(typed, accountId = null) == WhatToSave.Nothing) return@launch callback.onSuccess()
			graph.typed.keep(typed)
			// Android would open the page through the window of the other app, and that one is often gone by now.
			startActivity(Intent(this@FillService, SaveActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
			callback.onSuccess()
		}
	}

	/** The user name may have been on the page before. */
	private fun typedIn(contexts: List<FillContext>): Typed? {
		val pages = contexts.mapNotNull { askedPage(it.structure, it.focusedId) }
		val last = pages.lastOrNull() ?: return null
		if (last.screen.packageName == packageName) return null
		val fields = pages.filter { it.screen == last.screen }.flatMap { it.fields }.filter { it.typed.isNotEmpty() }
		// A new password counts and not the one before.
		val password = fields.lastOrNull { it.use == FieldUse.NewPassword } ?: fields.lastOrNull { it.use == FieldUse.Password } ?: return null
		val userName = fields.lastOrNull { it.use == FieldUse.UserName || it.use == FieldUse.NewUserName }
		return Typed(graph.callers.asking(last.screen), userName?.typed.orEmpty(), password.typed)
	}
}

/**
 * Another app has written what is read here, and it must not end this process with it. So whatever goes wrong,
 * also a tree that is too deep, gives [nothing]. It is away from the main thread, because it can be long.
 */
suspend fun <T> orElse(nothing: T, work: suspend () -> T): T =
	try {
		withContext(Dispatchers.Default) { work() }
	} catch (cancelled: CancellationException) {
		throw cancelled
	} catch (_: Exception) {
		nothing
	} catch (_: StackOverflowError) {
		nothing
	} catch (_: OutOfMemoryError) {
		nothing
	}

/** The lines below these fields, as Core is now. `null` before anybody has signed in. */
suspend fun AppGraph.linesFor(context: Context, screen: Screen, fields: List<Pair<AutofillId, FieldUse>>, keyboard: InlineSuggestionsRequest?): FillResponse? {
	// The time may be over while nobody was here.
	core.answer(RuntimeRequest.RecheckDevice)
	val accounts = accounts().filter { it.access != AccountAccessState.SignedOut }
	if (accounts.isEmpty()) return null
	val lines = Suggestions(context.inOwnLanguage(), screen, fields, keyboard)
	val open = accounts.filter { it.access == AccountAccessState.Unlocked }
	if (open.isEmpty()) return lines.locked(saveInfo(fields))
	return lines.open(logins.find(callers.asking(screen)).logins, open.active(settings.id.value)?.accountId, saveInfo(fields))
}

suspend fun AppGraph.accounts(): List<AccountStatus> {
	val status = core.observeOpen(ObservationRequest.RuntimeStatus(accountId = null)).firstOrNull()
	return (status as RuntimeProjection.RuntimeStatus?)?.value?.accounts.orEmpty()
}
