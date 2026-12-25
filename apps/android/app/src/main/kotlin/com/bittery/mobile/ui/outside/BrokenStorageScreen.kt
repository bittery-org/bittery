package com.bittery.mobile.ui.outside

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.LocalDataAccount
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** What is known about a reset. Core counts and deletes, this only asks. */
data class Reset(
	/** Whose changes would be lost. `null` until somebody wants to know. */
	val losing: List<LocalDataAccount>? = null,
	val isWorking: Boolean = false,
	val hasFailed: Boolean = false,
)

class BrokenStorageViewModel(private val core: CoreClient, private val onReset: () -> Unit) : ViewModel() {
	private val state = MutableStateFlow(Reset())
	val reset: StateFlow<Reset> = state

	fun ask() = work(Reset()) {
		val outcome = core.request(RuntimeRequest.InspectLocalData)
		val found = (outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.LocalData
		state.value = Reset(found?.accounts?.filter { it.unsentChanges != 0L }, hasFailed = found == null)
	}

	fun leave() {
		state.value = Reset()
	}

	fun reset() = work(state.value) {
		val outcome = core.request(RuntimeRequest.ResetLocalData)
		state.value = if (outcome is RuntimeOutcome.Succeeded) Reset() else state.value.copy(isWorking = false, hasFailed = true)
		if (outcome is RuntimeOutcome.Succeeded) onReset()
	}

	private fun work(before: Reset, action: suspend () -> Unit) {
		if (state.value.isWorking) return
		state.value = before.copy(isWorking = true, hasFailed = false)
		viewModelScope.launch { action() }
	}
}

@Composable
fun BrokenStorageScreen(core: CoreClient, onRetry: () -> Unit, onReset: () -> Unit) {
	val model = viewModel { BrokenStorageViewModel(core, onReset) }
	val reset by model.reset.collectAsStateWithLifecycle()
	MessagePage(R.drawable.lucide_triangle_alert, R.string.mobile_storage_title, R.string.mobile_storage_text) {
		Button(
			stringResource(R.string.outside_silent_retry),
			onRetry,
			kind = ButtonKind.Main,
			size = ButtonSize.Wide,
			sign = R.drawable.lucide_refresh_cw,
		)
		QuietLinks {
			QuietLink(stringResource(R.string.local_data_reset_action), model::ask, isEnabled = !reset.isWorking)
		}
		if (reset.losing == null && reset.hasFailed) Problem(stringResource(R.string.local_data_reset_inspect_failed))
	}
	reset.losing?.let { losing ->
		Question(
			title = stringResource(R.string.local_data_reset_title),
			text = stringResource(R.string.mobile_storage_reset_text),
			confirm = stringResource(R.string.local_data_reset_action),
			cancel = stringResource(R.string.local_data_reset_cancel),
			onConfirm = model::reset,
			onLeave = model::leave,
			isDangerous = true,
			busy = if (reset.isWorking) stringResource(R.string.local_data_reset_running) else null,
		) {
			if (losing.isEmpty()) Text(stringResource(R.string.local_data_reset_nothing_lost), color = look.inkSoft)
			else Losses(losing)
			if (reset.hasFailed) Problem(stringResource(R.string.mobile_storage_reset_failed), Modifier.padding(top = 12.dp))
		}
	}
}

@Composable
private fun Losses(losing: List<LocalDataAccount>) {
	Column(
		Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(12.dp),
		Arrangement.spacedBy(12.dp),
	) {
		for (account in losing)
			Column {
				Text(account.displayIdentity?.email ?: account.accountId, style = Type.small.medium)
				Text(
					when (val count = account.unsentChanges) {
						null -> stringResource(R.string.local_data_reset_unsent_unknown)
						1L -> stringResource(R.string.local_data_reset_unsent)
						else -> stringResource(R.string.local_data_reset_unsent_plural, count)
					},
					color = look.inkSoft,
					style = Type.small,
				)
			}
	}
}
