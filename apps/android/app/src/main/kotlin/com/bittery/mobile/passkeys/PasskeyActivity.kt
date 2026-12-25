package com.bittery.mobile.passkeys

import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.annotation.RequiresApi
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.credentials.CreatePublicKeyCredentialRequest
import androidx.credentials.CreatePublicKeyCredentialResponse
import androidx.credentials.GetCredentialResponse
import androidx.credentials.GetPublicKeyCredentialOption
import androidx.credentials.PublicKeyCredential
import androidx.credentials.exceptions.CreateCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.provider.PendingIntentHandler
import androidx.lifecycle.lifecycleScope
import com.bittery.mobile.PrivateActivity
import com.bittery.mobile.autofill.answer
import com.bittery.mobile.autofill.readOr
import com.bittery.mobile.core.protocol.PasskeyChoice
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.ui.filling.PasskeyPlaceScreen
import com.bittery.mobile.ui.filling.PasskeyTrouble
import com.bittery.mobile.ui.filling.PersonQuestion
import com.bittery.mobile.ui.root.RootScreen
import kotlinx.coroutines.launch

/**
 * Somebody has touched a line of Bittery in the sheet of Android. What the website asks comes from Android and not
 * from the app that asks, together with who that is.
 */
@RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
class PasskeyActivity : PrivateActivity() {
	override val isOpenedByOthers = true
	/** The Account that has to prove who holds the phone, and what happens then. */
	private class Proof(val accountId: String, val goOn: () -> Unit)

	private var isSeen by mutableStateOf(false)
	private var proof by mutableStateOf<Proof?>(null)
	private var trouble by mutableStateOf<PasskeyOutcome?>(null)
	private var isWorking by mutableStateOf(false)

	override fun onCreate(savedInstanceState: Bundle?) {
		super.onCreate(savedInstanceState)
		val task = intent.passkeyTask() ?: return finish()
		if (task is PasskeyTask.Use) use(task) else isSeen = true
		show {
			val ended = trouble
			when {
				ended != null -> PasskeyTrouble(ended, ::cancel)
				isSeen ->
					RootScreen(graph) { main ->
						when (task) {
							PasskeyTask.Unlock -> LaunchedEffect(Unit) { offer() }
							is PasskeyTask.Use -> LaunchedEffect(Unit) { if (proof == null) use(task) }
							PasskeyTask.Create -> newPasskey()?.let { (caller, wish) -> PasskeyPlaceScreen(graph.passkeys, main.account.accountId, caller, wish, isWorking, ::create, ::cancel) }
						}
						proof?.let { asked ->
							PersonQuestion(graph.core, asked.accountId, isNew = task == PasskeyTask.Create, onProved = {
								proof = null
								asked.goOn()
							}, onLeave = ::cancel)
						}
					}
			}
		}
	}

	private suspend fun offer() {
		val request = readOr(null) { PendingIntentHandler.retrieveBeginGetCredentialRequest(intent) } ?: return cancel()
		done { PendingIntentHandler.setBeginGetCredentialResponse(it, graph.passkeysFor(this, request)) }
	}

	private fun use(task: PasskeyTask.Use): Unit = work(task.accountId, { use(task) }) {
		val request = readOr(null) { PendingIntentHandler.retrieveProviderGetCredentialRequest(intent) }
		val option = request?.credentialOptions?.filterIsInstance<GetPublicKeyCredentialOption>()?.firstOrNull() ?: return@work null
		graph.passkeys.use(graph.callers.passkeyCaller(request.callingAppInfo), passkeyWish(option.requestJson) ?: return@work null, option.clientDataHash, task)
	}

	private fun create(place: PasskeyChoice): Unit = work(place.accountId, { create(place) }) {
		val (caller, wish, hash) = newPasskey() ?: return@work null
		graph.passkeys.create(caller, wish, hash, place)
	}

	private fun newPasskey() =
		readOr(null) { PendingIntentHandler.retrieveProviderCreateCredentialRequest(intent) }?.let { request ->
			(request.callingRequest as? CreatePublicKeyCredentialRequest)?.let { asked -> newPasskeyWish(asked.requestJson)?.let { Triple(graph.callers.passkeyCaller(request.callingAppInfo), it, asked.clientDataHash) } }
		}

	private fun work(accountId: String, again: () -> Unit, ask: suspend () -> PasskeyOutcome?) {
		if (isWorking) return
		isWorking = true
		lifecycleScope.launch {
			graph.core.answer(RuntimeRequest.RecheckDevice)
			val outcome = ask()
			isWorking = false
			when (outcome) {
				null -> cancel()
				is PasskeyOutcome.Done -> done { put(it, outcome.json) }
				PasskeyOutcome.NeedsPerson -> {
					proof = Proof(accountId, again)
					isSeen = true
				}
				PasskeyOutcome.Locked -> isSeen = true
				else -> trouble = outcome
			}
		}
	}

	private fun put(answer: Intent, json: String) {
		if (intent.passkeyTask() == PasskeyTask.Create) PendingIntentHandler.setCreateCredentialResponse(answer, CreatePublicKeyCredentialResponse(json))
		else PendingIntentHandler.setGetCredentialResponse(answer, GetCredentialResponse(PublicKeyCredential(json)))
	}

	/** The website hears no more than that nothing came of it. */
	private fun cancel() = done {
		if (intent.passkeyTask() == PasskeyTask.Create) PendingIntentHandler.setCreateCredentialException(it, CreateCredentialCancellationException())
		else PendingIntentHandler.setGetCredentialException(it, GetCredentialCancellationException())
	}

	private inline fun done(fill: (Intent) -> Unit) {
		setResult(Activity.RESULT_OK, Intent().also(fill))
		finish()
	}
}
