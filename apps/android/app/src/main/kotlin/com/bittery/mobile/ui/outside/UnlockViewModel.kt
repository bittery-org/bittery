package com.bittery.mobile.ui.outside

import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.ui.text
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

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

class UnlockViewModel(private val core: CoreClient, private val accountId: String) : ViewModel() {
	/** Only here, and only until it is sent. */
	val masterPassword = TextFieldState()
	private val state = MutableStateFlow<Unlock>(Unlock.Asking)
	val unlock: StateFlow<Unlock> = state
	private var tries = 0

	fun unlock() {
		if (state.value is Unlock.Working || state.value is Unlock.Paused) return
		if (masterPassword.text.isEmpty()) return refuse(R.string.master_password_missing)
		val request = RuntimeRequest.QuickUnlock(accountId, masterPassword.text.toString())
		masterPassword.clearText()
		state.value = Unlock.Working
		viewModelScope.launch {
			when (val outcome = core.request(request)) {
				// The gate opens as soon as Core says so, and this page goes with it.
				is RuntimeOutcome.Succeeded -> Unit
				is RuntimeOutcome.Failed -> onFailure(outcome.value)
			}
		}
	}

	private suspend fun onFailure(error: RuntimeError) {
		val seconds = error.teamPageProblem?.retryAfterSeconds?.toInt()
		when {
			error.code == RuntimeErrorCode.RateLimited && seconds != null -> pause(seconds)
			// A Lock was faster. The page stays what it is.
			error.code == RuntimeErrorCode.Cancelled -> state.value = Unlock.Asking
			error.code == RuntimeErrorCode.CredentialsRejected ->
				refuse(if (tries + 1 < STUBBORN_TRIES) R.string.unlock_wrong else R.string.unlock_wrong_again)
			else -> refuse(error.code.text)
		}
	}

	private fun refuse(@StringRes problem: Int) {
		state.value = Unlock.Refused(problem, ++tries)
	}

	private suspend fun pause(seconds: Int) {
		for (left in seconds downTo 1) {
			state.value = Unlock.Paused(left)
			delay(1_000)
		}
		state.value = Unlock.Rested
	}

	override fun onCleared() = masterPassword.clearText()
}
