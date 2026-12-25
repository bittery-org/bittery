package com.bittery.mobile.ui.outside

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.Question

/** The Session at the Server is over, and the Account stays open. With the master password everything goes on. */
@Composable
fun SessionEndedQuestion(core: CoreClient, accountId: String, onRefused: (RuntimeErrorCode) -> Unit, onLeave: () -> Unit) {
	// It ends with the question, and what somebody typed ends with it.
	val model =
		viewModel(rememberViewModelStoreOwner(), key = "session $accountId") {
			UnlockViewModel(core, accountId, "", asksAtOnce = false, onOpen = { onLeave() }, onRefused, R.string.session_ended_error_rejected)
		}
	val unlock by model.unlock.collectAsStateWithLifecycle()
	Question(
		stringResource(R.string.session_ended_dialog_title),
		stringResource(R.string.session_ended_dialog_submit),
		onConfirm = model::unlock,
		onLeave,
		cancel = stringResource(R.string.cancel),
		text = stringResource(R.string.session_ended_dialog_description),
		busy = if (unlock is Unlock.Working) stringResource(R.string.session_ended_dialog_busy) else null,
	) {
		PasswordField(model, isPaused = unlock is Unlock.Paused)
		when (val now = unlock) {
			is Unlock.Refused -> Problem(stringResource(now.problem), Modifier.padding(top = 8.dp))
			is Unlock.Paused -> Problem(stringResource(R.string.unlock_pause), Modifier.padding(top = 8.dp))
			else -> Unit
		}
	}
}
