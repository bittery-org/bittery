package com.bittery.mobile.passkeys

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.os.Build
import android.os.CancellationSignal
import android.os.OutcomeReceiver
import androidx.annotation.RequiresApi
import androidx.credentials.exceptions.ClearCredentialException
import androidx.credentials.exceptions.CreateCredentialException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.provider.AuthenticationAction
import androidx.credentials.provider.BeginCreateCredentialRequest
import androidx.credentials.provider.BeginCreateCredentialResponse
import androidx.credentials.provider.BeginCreatePublicKeyCredentialRequest
import androidx.credentials.provider.BeginGetCredentialRequest
import androidx.credentials.provider.BeginGetCredentialResponse
import androidx.credentials.provider.BeginGetPublicKeyCredentialOption
import androidx.credentials.provider.CallingAppInfo
import androidx.credentials.provider.CreateEntry
import androidx.credentials.provider.CredentialProviderService
import androidx.credentials.provider.ProviderClearCredentialStateRequest
import androidx.credentials.provider.PublicKeyCredentialEntry
import com.bittery.mobile.AppGraph
import com.bittery.mobile.BitteryApp
import com.bittery.mobile.R
import com.bittery.mobile.autofill.Callers
import com.bittery.mobile.autofill.accounts
import com.bittery.mobile.autofill.answer
import com.bittery.mobile.autofill.nextNumber
import com.bittery.mobile.autofill.orElse
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.PasskeyCaller
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.platform.inOwnLanguage
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

private const val TASK = "com.bittery.mobile.PASSKEY"

/** What a line of Bittery in the sheet of Android does when somebody touches it. */
@Serializable
sealed interface PasskeyTask {
	@Serializable
	data object Unlock : PasskeyTask

	@Serializable
	data class Use(val accountId: String, val itemId: String, val credentialId: String) : PasskeyTask

	@Serializable
	data object Create : PasskeyTask
}

fun Intent.passkeyTask() = getStringExtra(TASK)?.let { Json.decodeFromString<PasskeyTask>(it) }

/** Android itself starts it, and adds what the website asks and who asks. So it has to be mutable. */
@RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
private fun Context.pendingPasskey(task: PasskeyTask): PendingIntent {
	val intent = Intent(this, PasskeyActivity::class.java).putExtra(TASK, Json.encodeToString(task))
	return PendingIntent.getActivity(this, nextNumber(), intent, PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_CANCEL_CURRENT)
}

/** Android asks it whether Bittery has a passkey. Before Android 14 no app can answer that. */
@RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
class PasskeyService : CredentialProviderService() {
	private val graph
		get() = (application as BitteryApp).graph

	override fun onBeginGetCredentialRequest(
		request: BeginGetCredentialRequest,
		cancellationSignal: CancellationSignal,
		callback: OutcomeReceiver<BeginGetCredentialResponse, GetCredentialException>,
	) {
		val job = graph.scope.launch { callback.onResult(orElse(BeginGetCredentialResponse()) { graph.passkeysFor(this@PasskeyService, request) }) }
		cancellationSignal.setOnCancelListener(job::cancel)
	}

	override fun onBeginCreateCredentialRequest(
		request: BeginCreateCredentialRequest,
		cancellationSignal: CancellationSignal,
		callback: OutcomeReceiver<BeginCreateCredentialResponse, CreateCredentialException>,
	) {
		val job = graph.scope.launch {
			val isPossible = orElse(false) {
				request is BeginCreatePublicKeyCredentialRequest && newPasskeyWish(request.requestJson)?.isPossible == true && graph.accounts().any { it.access != AccountAccessState.SignedOut }
			}
			// Where it goes is asked in Bittery, behind the lock.
			val entry = CreateEntry.Builder(getString(R.string.mobile_app_name), pendingPasskey(PasskeyTask.Create)).setIcon(Icon.createWithResource(this@PasskeyService, R.mipmap.ic_launcher)).build()
			callback.onResult(BeginCreateCredentialResponse(createEntries = if (isPossible) listOf(entry) else emptyList()))
		}
		cancellationSignal.setOnCancelListener(job::cancel)
	}

	/** An app that signs somebody out has nothing to do with what is saved here. */
	override fun onClearCredentialStateRequest(request: ProviderClearCredentialStateRequest, cancellationSignal: CancellationSignal, callback: OutcomeReceiver<Void?, ClearCredentialException>) = callback.onResult(null)
}

/** The passkeys for this request, as Core is now. */
@RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
suspend fun AppGraph.passkeysFor(context: Context, request: BeginGetCredentialRequest): BeginGetCredentialResponse {
	core.answer(RuntimeRequest.RecheckDevice)
	val options = request.beginGetCredentialOptions.filterIsInstance<BeginGetPublicKeyCredentialOption>()
	val app = request.callingAppInfo
	val accounts = accounts().filter { it.access != AccountAccessState.SignedOut }
	if (options.isEmpty() || app == null || accounts.isEmpty()) return BeginGetCredentialResponse()
	if (accounts.none { it.access == AccountAccessState.Unlocked }) {
		val unlock = AuthenticationAction(context.inOwnLanguage().getString(R.string.mobile_fill_unlock), context.pendingPasskey(PasskeyTask.Unlock))
		return BeginGetCredentialResponse(authenticationActions = listOf(unlock))
	}
	val caller = callers.passkeyCaller(app)
	val entries = options.flatMap { option ->
		val wish = passkeyWish(option.requestJson) ?: return@flatMap emptyList()
		passkeys.find(caller, wish).mapNotNull { choice ->
			val task = PasskeyTask.Use(choice.accountId, choice.itemId ?: return@mapNotNull null, choice.credentialId ?: return@mapNotNull null)
			PublicKeyCredentialEntry.Builder(context, choice.userName.ifEmpty { choice.title }, context.pendingPasskey(task), option).setDisplayName(choice.title).build()
		}
	}
	return BeginGetCredentialResponse(credentialEntries = entries)
}

/**
 * A browser on the list says for which website it asks. AndroidX compares its certificate with the list. Every
 * other app speaks only for itself, whatever it says.
 */
@RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
fun Callers.passkeyCaller(app: CallingAppInfo): PasskeyCaller {
	val origin =
		try {
			app.getOrigin(browserList)
		} catch (_: IllegalStateException) {
			null
		}
	if (origin != null) return PasskeyCaller.Browser(origin.removeSuffix("/"))
	return PasskeyCaller.App(certificates = certificatesOf(app.signingInfo), packageName = app.packageName)
}
