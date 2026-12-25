package com.bittery.mobile.ui.outside

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.ui.account.CODE_LENGTH
import com.bittery.mobile.ui.account.LAST_CHARACTERS
import com.bittery.mobile.ui.account.MAYBE_APPLIED
import com.bittery.mobile.ui.account.NewMasterPassword
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.kit.KeyEntry
import com.bittery.mobile.ui.kit.PrintedKey
import com.bittery.mobile.ui.sharing.EMAIL
import com.bittery.mobile.ui.text
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** Somebody who has their kit, but not their master password any more. */
class Forgotten(
	/** For Core alone. It may be the whole address. */
	val serverUrl: String,
	val email: String,
	val allowsPlainHttp: Boolean,
	/** Nothing while nobody has asked the Server. */
	val sendsMail: Boolean? = null,
)

enum class RecoverStep(val number: Int) { Email(1), Code(2), RecoveryKey(3), Password(4), Kit(5), Check(5) }

/** How the last try ended without new credentials that this page could show. */
enum class NotRecovered(@StringRes val title: Int, @StringRes val text: Int) {
	NotChanged(R.string.recover_not_changed_title, R.string.recover_not_changed_text),
	Unknown(R.string.recover_unknown_title, R.string.recover_unknown_text),
}

/** The new kit. Without [accountId] this phone could not open the Account. */
class Recovered(val kit: EmergencyKit, val name: String, val accountId: String?)

/** Email, code, Recovery Key, a new password, a new kit. The keys live only here. */
class RecoverViewModel(
	private val core: CoreClient,
	private val who: Forgotten,
	/** Lives longer than this page. */
	private val scope: CoroutineScope,
	private val onLeave: () -> Unit,
	private val onDone: (accountId: String?) -> Unit,
) : ViewModel() {
	val steps = mutableStateListOf(RecoverStep.Email)
	val email = TextFieldState(who.email)
	val code = TextFieldState()
	val recoveryKey = KeyEntry(core, PrintedKey.Recovery, viewModelScope, ::address) { who.serverUrl }
	val password = NewMasterPassword(core, viewModelScope)
	val again = TextFieldState()
	val lastCharacters = TextFieldState()

	@get:StringRes
	var problem by mutableStateOf<Int?>(null)
		private set
	var isNotTheSame by mutableStateOf(false)
		private set
	var isSentAgain by mutableStateOf(false)
		private set
	var isWorking by mutableStateOf(false)
		private set
	var sendsMail by mutableStateOf(who.sendsMail ?: true)
		private set
	var ended by mutableStateOf<NotRecovered?>(null)
		private set
	var recovered by mutableStateOf<Recovered?>(null)
		private set

	init {
		viewModelScope.launch {
			snapshotFlow { listOf(email, code, password.text, again, lastCharacters).map { it.text.toString() } }.drop(1).collect {
				problem = null
				isNotTheSame = false
			}
		}
		if (who.sendsMail == null)
			viewModelScope.launch {
				val answer = core.request(RuntimeRequest.FindServer(who.serverUrl, who.allowsPlainHttp)) as? RuntimeOutcome.Succeeded
				((answer?.value as? RuntimeResponse.ServerSearched)?.answer as? ServerSearch.Found)?.let { sendsMail = it.sendsMail }
			}
	}

	fun address() = email.text.trim().toString().lowercase()

	fun back() {
		if (isWorking) return
		problem = null
		when (steps.last()) {
			RecoverStep.Email -> onLeave()
			// The old kit is worth nothing any more, so nobody leaves the new one by accident.
			RecoverStep.Kit -> Unit
			else -> steps.removeAt(steps.lastIndex)
		}
	}

	fun sendCode() = work {
		if (!EMAIL.matches(address())) return@work fail(R.string.sign_in_email_invalid)
		if (!send()) return@work
		ended = null
		steps += RecoverStep.Code
	}

	fun sendAgain() = work {
		isSentAgain = false
		isSentAgain = send()
	}

	/** The Server never says whether there is an Account for this address. */
	private suspend fun send(): Boolean {
		val outcome = core.request(RuntimeRequest.SendRecoveryCode(email = address(), insecureTransportConfirmed = who.allowsPlainHttp, serverUrl = who.serverUrl))
		if (outcome is RuntimeOutcome.Failed)
			fail(if (outcome.value.code == RuntimeErrorCode.AuthenticationUnavailable) R.string.recover_email_refused else outcome.value.code.text)
		return outcome is RuntimeOutcome.Succeeded
	}

	fun checkCode() = work {
		if (code.text.length != CODE_LENGTH) return@work
		val request =
			RuntimeRequest.VerifyRecovery(code = code.text.toString(), email = address(), insecureTransportConfirmed = who.allowsPlainHttp, serverUrl = who.serverUrl)
		when (val outcome = core.request(request)) {
			is RuntimeOutcome.Failed -> fail(outcome.value.code.text)
			is RuntimeOutcome.Succeeded ->
				if ((outcome.value as RuntimeResponse.RecoveryCodeChecked).accepted) steps += RecoverStep.RecoveryKey else fail(R.string.recover_code_wrong)
		}
	}

	fun takeKey() {
		if (recoveryKey.isRight()) steps += RecoverStep.Password
	}

	fun recover() = work {
		val new = password.text.text.toString()
		if (password.isTooShort) return@work fail(R.string.master_password_too_short)
		if (new != again.text.toString()) {
			isNotTheSame = true
			return@work
		}
		when (val outcome = core.request(RuntimeRequest.RecoverAccount(newMasterPassword = new, recoveryKey = recoveryKey.text.text.toString()))) {
			is RuntimeOutcome.Succeeded ->
				when (val answer = outcome.value) {
					is RuntimeResponse.AccountRecovered -> show(answer)
					else -> {
						steps.removeAt(steps.lastIndex)
						recoveryKey.problem = R.string.recover_key_rejected
					}
				}
			is RuntimeOutcome.Failed ->
				when (val code = outcome.value.code) {
					// The code still counts, so the person stays here and tries again later.
					RuntimeErrorCode.RateLimited -> fail(code.text)
					RuntimeErrorCode.ConnectionRequired, RuntimeErrorCode.RetryableTransport -> fail(R.string.recover_password_no_connection)
					else -> begin(if (code in MAYBE_APPLIED) NotRecovered.Unknown else NotRecovered.NotChanged)
				}
		}
	}

	private suspend fun show(answer: RuntimeResponse.AccountRecovered) {
		val accountId = answer.accountId
		val whole = accountId?.let { core.request(RuntimeRequest.ReadServerAddress(it)) as? RuntimeOutcome.Succeeded }
		val kit =
			EmergencyKit(
				email = address(),
				recoveryKey = recoveryKey.text.text.toString(),
				secretKey = answer.secretKey,
				// The keys are shown only now, so a missing address does not hold them back.
				serverUrl = (whole?.value as? RuntimeResponse.ServerAddress)?.address ?: who.serverUrl,
			)
		val status = core.observe(ObservationRequest.RuntimeStatus(accountId = null)).filterNotNull().first() as RuntimeProjection.RuntimeStatus
		val name = status.value.accounts.find { it.accountId == accountId }?.displayIdentity?.name.orEmpty()
		recovered = Recovered(kit, name.ifEmpty(::address), accountId)
		steps += RecoverStep.Kit
		steps.removeRange(0, steps.lastIndex)
		forgetWords()
	}

	private fun begin(why: NotRecovered) {
		ended = why
		steps.removeRange(1, steps.size)
		forgetWords()
	}

	fun noteSaved(isSaved: Boolean) {
		if (!isSaved) fail(R.string.kit_download_failed)
		else if (steps.last() == RecoverStep.Kit) steps += RecoverStep.Check
	}

	/** Whoever has looked at the sheet can write its end. The settings say that from now on. */
	fun check() {
		val typed = lastCharacters.text.toString()
		val now = recovered ?: return
		if (typed.length != LAST_CHARACTERS || now.kit.secretKey?.endsWith(typed) != true) return fail(R.string.kit_check_wrong)
		if (now.accountId != null) scope.launch { core.request(RuntimeRequest.CheckEmergencyKit(accountId = now.accountId, lastCharacters = typed)) }
		finish()
	}

	fun finish() = onDone(recovered?.accountId)

	private fun fail(@StringRes text: Int) {
		problem = text
	}

	private fun work(action: suspend () -> Unit) {
		if (isWorking) return
		isWorking = true
		problem = null
		viewModelScope.launch {
			try {
				action()
			} finally {
				isWorking = false
			}
		}
	}

	private fun forgetWords() = listOf(code, recoveryKey.text, password.text, again).forEach(TextFieldState::clearText)

	override fun onCleared() {
		forgetWords()
		recovered = null
		// Core keeps the proof of the address until then.
		scope.launch { core.request(RuntimeRequest.DiscardAccountSetup) }
	}
}
