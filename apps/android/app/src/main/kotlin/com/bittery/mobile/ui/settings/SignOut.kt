package com.bittery.mobile.ui.settings

import androidx.annotation.StringRes
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeardownPhase
import com.bittery.mobile.core.protocol.TeardownStatus
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.launch

/** What is left of an Account on this phone. Empty when Core refused, because nobody knows then. */
private suspend fun remove(core: CoreClient, accountId: String): List<TeardownPhase>? {
	val answer = core.request(RuntimeRequest.RemoveAccount(accountId)) as? RuntimeOutcome.Succeeded
	val end = answer?.value as? RuntimeResponse.Teardown ?: return emptyList()
	return end.failures.takeIf { end.status != TeardownStatus.Complete }
}

/** Signing out removes the Account from this phone. A phone that somebody gives away must not keep the Secret Key. */
@Composable
fun SignOutQuestion(core: CoreClient, accountId: String, onLeave: () -> Unit) {
	var left by remember { mutableStateOf<List<TeardownPhase>?>(null) }
	var isRemoving by remember { mutableStateOf(false) }
	val scope = rememberCoroutineScope()
	val areas = left
	Question(
		stringResource(if (areas == null) R.string.nav_log_out_confirm_title else R.string.nav_log_out_incomplete_title),
		stringResource(if (areas == null) R.string.nav_log_out_confirm_action else R.string.nav_log_out_incomplete_retry),
		onConfirm = {
			isRemoving = true
			scope.launch {
				left = remove(core, accountId)
				isRemoving = false
				if (left == null) onLeave()
			}
		},
		onLeave,
		cancel = stringResource(if (areas == null) R.string.nav_log_out_confirm_cancel else R.string.nav_log_out_incomplete_close),
		text =
			stringResource(
				when {
					areas == null -> R.string.nav_log_out_confirm_description
					areas.isEmpty() -> R.string.nav_log_out_incomplete_refused
					else -> R.string.nav_log_out_incomplete_description
				},
			),
		isDangerous = true,
		busy = if (isRemoving) stringResource(R.string.nav_log_out_busy) else null,
		content = if (areas.isNullOrEmpty()) null else ({ for (area in areas) Text("• " + stringResource(area.text), color = look.inkSoft) }),
	)
}

@get:StringRes
private val TeardownPhase.text
	get() =
		when (this) {
			TeardownPhase.Replica -> R.string.teardown_area_replica
			TeardownPhase.PlatformStorage -> R.string.teardown_area_platform_storage
		}
