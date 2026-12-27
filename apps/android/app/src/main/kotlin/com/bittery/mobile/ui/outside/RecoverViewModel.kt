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
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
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

enum class RecoverStep { Email, Code, RecoveryKey, Password, Kit, Check }

/** How the last try ended without new credentials that this page knows of. */
enum class NotRecovered(@StringRes val title: Int, @StringRes val text: Int) {
	NotChanged(R.string.recover_not_changed_title, R.string.recover_not_changed_text),
	Unknown(R.string.recover_unknown_title, R.string.recover_unknown_text),
}

/** The Server has changed nothing, and the same step can be tried again with the same keys. */
private val MAY_TRY_AGAIN = setOf(RuntimeErrorCode.RateLimited, RuntimeErrorCode.ConnectionRequired, RuntimeErrorCode.RetryableTransport)

/**
 * Email, code, Recovery Key, a new password, a new kit. The keys live only here. Nothing changes before the
 * new kit is saved, so one of the two sheets always opens the Account.
 */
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
	/** Nobody reads about a mail before it is certain that this Server sends any. */
	var sendsMail by mutableStateOf(who.sendsMail ?: false)
		private set
	var ended by mutableStateOf<NotRecovered?>(null)
		private set

	/** The new sheet. It counts once the Account is recovered. */
	var kit by mutableStateOf<EmergencyKit?>(null)
		private set

	/** The old key that [kit] takes the place of. */
	private var replacedKey: String? = null

	/** The address of the recovery that Core knows of. Nothing before the first one. */
	private var begunFor: String? = null

	init {
		viewModelScope.launch {
			snapshotFlow { listOf(email, code, password.text, again, lastCharacters).map { it.text.toString() } }.drop(1).collect {
				problem = null
				isNotTheSame = false
			}
		}
		if (who.sendsMail == null) viewModelScope.launch { findServer()?.let { if (begunFor == null) sendsMail = it.sendsMail } }
	}

	private suspend fun findServer(): ServerSearch.Found? {
		val outcome = core.answer(RuntimeRequest.FindServer(who.serverUrl, who.allowsPlainHttp)) as? RuntimeResponse.ServerSearched
		return outcome?.answer as? ServerSearch.Found
	}

	/** Where a step is among all of them. A Server that sends no mail skips the code, and the check belongs to the kit. */
	fun place(step: RecoverStep): Pair<Int, Int> {
		val steps = RecoverStep.entries.filter { it != RecoverStep.Check && (sendsMail || it != RecoverStep.Code) }
		return (if (step == RecoverStep.Check) steps.size else steps.indexOf(step) + 1) to steps.size
	}

	fun address() = email.text.trim().toString().lowercase()

	fun back() {
		if (isWorking) return
		problem = null
		when (steps.last()) {
			RecoverStep.Email -> onLeave()
			else -> steps.removeAt(steps.lastIndex)
		}
	}

	fun sendCode() = work {
		if (!EMAIL.matches(address())) return@work fail(R.string.sign_in_email_invalid)
		val isCodeNeeded = send() ?: return@work
		ended = null
		steps += if (isCodeNeeded) RecoverStep.Code else RecoverStep.RecoveryKey
	}

	fun sendAgain() = work {
		isSentAgain = false
		isSentAgain = send() ?: return@work
		// Otherwise the Server sends no mail any more.
		if (!isSentAgain) steps[steps.lastIndex] = RecoverStep.RecoveryKey
	}

	/**
	 * Begins a recovery. Whether the person has to enter a code, or nothing if it went wrong. The Server never says
	 * whether there is an Account for this address.
	 */
	private suspend fun send(): Boolean? {
		val outcome = core.request(RuntimeRequest.SendRecoveryCode(email = address(), insecureTransportConfirmed = who.allowsPlainHttp, serverUrl = who.serverUrl))
		if (outcome is RuntimeOutcome.Failed)
			fail(if (outcome.value.code == RuntimeErrorCode.AuthenticationUnavailable) R.string.recover_email_refused else outcome.value.code.text)
		val begun = (outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.RecoveryBegun ?: return null
		// What somebody wrote belongs to the address. Core has forgotten the keys of the kit in every case.
		if (begunFor != address()) forgetWords()
		kit = null
		begunFor = address()
		sendsMail = begun.codeRequired
		return begun.codeRequired
	}

	fun checkCode() = work {
		if (code.text.length != CODE_LENGTH) return@work
		val request =
			RuntimeRequest.VerifyRecovery(code = code.text.toString(), email = address(), insecureTransportConfirmed = who.allowsPlainHttp, serverUrl = who.serverUrl)
		when (val outcome = core.request(request)) {
			is RuntimeOutcome.Failed -> fail(outcome.value.code.text)
			is RuntimeOutcome.Succeeded ->
				if ((outcome.value as RuntimeResponse.RecoveryCodeChecked).accepted) {
					kit = null
					steps += RecoverStep.RecoveryKey
				} else fail(R.string.recover_code_wrong)
		}
	}

	/** Core checks the old key and makes the two of the new sheet. Nothing has changed yet. */
	fun checkKey() = work {
		if (!recoveryKey.isRight()) return@work
		// Whoever comes back with the same key may have saved the new sheet already, so it stays the same.
		val key = recoveryKey.text.text.toString()
		if (kit == null || key != replacedKey) kit = prepare(key)
		replacedKey = key
		if (kit != null) steps += RecoverStep.Password
	}

	private suspend fun prepare(key: String): EmergencyKit? {
		when (val outcome = core.request(RuntimeRequest.PrepareRecovery(key))) {
			is RuntimeOutcome.Succeeded ->
				when (val answer = outcome.value) {
					is RuntimeResponse.RecoveryPrepared -> return answer.kit
					else -> recoveryKey.problem = R.string.recover_key_rejected
				}
			is RuntimeOutcome.Failed -> {
				val code = outcome.value.code
				if (code in MAY_TRY_AGAIN) recoveryKey.problem = code.text else begin(NotRecovered.NotChanged)
			}
		}
		return null
	}

	fun takePassword() {
		problem = null
		when {
			password.isTooShort -> fail(R.string.master_password_too_short)
			!password.text.text.contentEquals(again.text) -> isNotTheSame = true
			else -> steps += RecoverStep.Kit
		}
	}

	fun noteSaved(isSaved: Boolean) {
		if (!isSaved) fail(R.string.kit_download_failed)
		else if (steps.last() == RecoverStep.Kit) steps += RecoverStep.Check
	}

	/** Whoever has looked at the sheet can write its end. The settings say that from now on. */
	fun check() {
		val typed = lastCharacters.text.toString()
		if (typed.length != LAST_CHARACTERS || kit?.secretKey?.endsWith(typed) != true) return fail(R.string.kit_check_wrong)
		recover(typed)
	}

	fun checkLater() = recover(null)

	/** Only now the new sheet counts, and the old one does not any more. */
	private fun recover(lastCharacters: String?) = work {
		when (val outcome = core.request(RuntimeRequest.RecoverAccount(newMasterPassword = password.text.text.toString()))) {
			is RuntimeOutcome.Succeeded -> {
				val accountId = (outcome.value as RuntimeResponse.AccountRecovered).accountId
				if (accountId != null && lastCharacters != null) scope.launch { core.request(RuntimeRequest.CheckEmergencyKit(accountId = accountId, lastCharacters = lastCharacters)) }
				onDone(accountId)
			}
			is RuntimeOutcome.Failed ->
				when (val code = outcome.value.code) {
					RuntimeErrorCode.RateLimited -> fail(code.text)
					in MAY_TRY_AGAIN -> fail(R.string.recover_password_no_connection)
					else -> begin(if (code in MAYBE_APPLIED) NotRecovered.Unknown else NotRecovered.NotChanged)
				}
		}
	}

	private fun begin(why: NotRecovered) {
		ended = why
		steps.removeRange(1, steps.size)
		forgetWords()
	}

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

	private fun forgetWords() {
		listOf(code, recoveryKey.text, password.text, again, lastCharacters).forEach(TextFieldState::clearText)
		kit = null
		replacedKey = null
	}

	override fun onCleared() {
		forgetWords()
		// Core keeps the proof of the address until then.
		scope.launch { core.request(RuntimeRequest.DiscardAccountSetup) }
	}
}
