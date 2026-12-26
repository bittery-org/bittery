package com.bittery.mobile.ui.outside

import android.os.SystemClock
import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.problem
import com.bittery.mobile.core.protocol.BiometricFailure
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.text
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** From here on it is probably no slip of the finger. */
private const val STUBBORN_TRIES = 3

sealed interface Unlock {
	data object Asking : Unlock

	data object Working : Unlock

	/** [times] tells the same sentence apart when it is said again. */
	data class Refused(@StringRes val problem: Int, val times: Int) : Unlock

	data class Paused(val secondsLeft: Int) : Unlock

	data object Rested : Unlock
}

/** What the finger or the face can do here. */
enum class Biometrics { Off, Ready, PasswordDue }

class UnlockViewModel(
	private val core: CoreClient,
	private val accountId: String,
	/** What the prompt of the system says. */
	private val prompt: String,
	/** Whoever has locked by hand wants it locked. Everybody else is asked at once. */
	asksAtOnce: Boolean,
	/** The same password may open the other Accounts of this phone too. A finger has none. */
	private val onOpen: (masterPassword: String?) -> Unit = {},
	/** The Server opens this Account no more. */
	private val onRefused: (RuntimeErrorCode) -> Unit = {},
	/** What is said about a wrong password, where more is known than that. */
	@StringRes private val wrong: Int? = null,
	/** Goes on while the phone sleeps. */
	private val clock: () -> Long = SystemClock::elapsedRealtime,
) : ViewModel() {
	/** Only here, and only until it is sent. */
	val masterPassword = TextFieldState()
	private val state = MutableStateFlow<Unlock>(Unlock.Asking)
	val unlock: StateFlow<Unlock> = state
	private var wrongTries = 0
	private var times = 0

	/** Something was changed elsewhere. Then the right password can fail, because the Secret Key here is the old one. */
	var isSessionOver = false
		set(isOver) {
			field = isOver
			// Core often finds out with the try that has just failed.
			val now = state.value
			if (isOver && now is Unlock.Refused && now.problem == R.string.unlock_wrong) state.value = now.copy(problem = R.string.unlock_wrong_ended)
		}
	private val finger = MutableStateFlow(Biometrics.Off)
	val biometrics: StateFlow<Biometrics> = finger

	init {
		viewModelScope.launch {
			lookAtBiometrics()
			if (asksAtOnce && finger.value == Biometrics.Ready) unlockWithBiometrics()
		}
	}

	private suspend fun lookAtBiometrics() {
		val answer = core.answer(RuntimeRequest.BiometricAvailability(listOf(accountId))) as? RuntimeResponse.BiometricAvailability
		val own = answer?.accounts?.find { it.accountId == accountId }
		finger.value =
			when {
				own?.enabled != true -> Biometrics.Off
				own.failure == null -> Biometrics.Ready
				own.failure == BiometricFailure.PasswordRequired -> Biometrics.PasswordDue
				else -> Biometrics.Off
			}
	}

	fun unlockWithBiometrics() {
		if (state.value is Unlock.Working || state.value is Unlock.Paused) return
		state.value = Unlock.Working
		viewModelScope.launch {
			when (val outcome = core.request(RuntimeRequest.BiometricUnlock(accountId, prompt))) {
				is RuntimeOutcome.Failed -> onFailure(outcome.value)
				is RuntimeOutcome.Succeeded -> {
					val answer = outcome.value as RuntimeResponse.BiometricUnlock
					when (answer.accounts.find { it.accountId == accountId }?.failure) {
						// The gate opens as soon as Core says so, and this page goes with it.
						null -> onOpen(null)
						BiometricFailure.Cancelled -> state.value = Unlock.Asking
						else -> refuse(R.string.unlock_biometric_failed)
					}
				}
			}
			lookAtBiometrics()
		}
	}

	fun unlock() {
		if (state.value is Unlock.Working || state.value is Unlock.Paused) return
		if (masterPassword.text.isEmpty()) return refuse(R.string.master_password_missing)
		val request = RuntimeRequest.QuickUnlock(accountId, masterPassword.text.toString())
		masterPassword.clearText()
		state.value = Unlock.Working
		viewModelScope.launch {
			// The gate opens as soon as Core says so, and this page goes with it, often before the answer is here.
			val outcome =
				withContext(NonCancellable) {
					core.request(request).also {
						if (it is RuntimeOutcome.Succeeded) onOpen(request.masterPassword)
						val code = it.problem
						if (code == RuntimeErrorCode.AccountLocked || code == RuntimeErrorCode.AccountDeleted) onRefused(code)
					}
				}
			if (outcome is RuntimeOutcome.Failed) onFailure(outcome.value)
		}
	}

	private suspend fun onFailure(error: RuntimeError) {
		val seconds = error.teamPageProblem?.retryAfterSeconds?.toInt()
		when {
			error.code == RuntimeErrorCode.RateLimited && seconds != null -> pause(seconds)
			// A Lock was faster. The page stays what it is.
			error.code == RuntimeErrorCode.Cancelled -> state.value = Unlock.Asking
			error.code == RuntimeErrorCode.CredentialsRejected -> {
				wrongTries++
				refuse(wrong ?: if (isSessionOver) R.string.unlock_wrong_ended else if (wrongTries < STUBBORN_TRIES) R.string.unlock_wrong else R.string.unlock_wrong_again)
			}
			else -> refuse(error.code.text)
		}
	}

	private fun refuse(@StringRes problem: Int) {
		state.value = Unlock.Refused(problem, ++times)
	}

	private suspend fun pause(seconds: Int) {
		val end = clock() + seconds * 1_000L
		while (true) {
			val left = (end - clock() + 999) / 1_000
			if (left <= 0) break
			state.value = Unlock.Paused(left.toInt())
			delay(1_000)
		}
		state.value = Unlock.Rested
	}

	override fun onCleared() = masterPassword.clearText()
}
