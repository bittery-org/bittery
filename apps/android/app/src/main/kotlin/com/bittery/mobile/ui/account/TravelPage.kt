package com.bittery.mobile.ui.account

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TravelModeCommandResult
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.Chosen
import com.bittery.mobile.ui.components.ManyChoiceSheet
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.vaults.isShared
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** Only the Vaults that somebody needs on the way stay on their Devices. */
class TravelViewModel(private val core: CoreClient, private val account: AccountViewModel, vaults: List<VaultProjection>, private val onDone: () -> Unit) : ViewModel() {
	var staying by mutableStateOf(vaults.filter { !it.isShared }.map { it.vaultId })
	val masterPassword = TextFieldState()

	@get:StringRes
	var problem by mutableStateOf<Int?>(null)
		private set
	var isBusy by mutableStateOf(false)
		private set

	init {
		viewModelScope.launch { snapshotFlow { masterPassword.text.toString() }.drop(1).collect { problem = null } }
	}

	fun begin() = run(RuntimeRequest.EnableTravelMode(account.accountId, staying), R.string.travel_on_now)

	fun end() {
		if (masterPassword.text.isEmpty()) problem = R.string.master_password_missing
		else run(RuntimeRequest.DisableTravelMode(account.accountId, masterPassword.text.toString()), R.string.travel_off_now)
	}

	private fun run(request: RuntimeRequest, @StringRes done: Int) {
		if (isBusy) return
		isBusy = true
		viewModelScope.launch {
			val outcome = core.request(request)
			isBusy = false
			problem =
				when (outcome) {
					is RuntimeOutcome.Failed ->
						// The Server says no in the same way to a wrong password and to an old sign-in.
						if (outcome.value.code == RuntimeErrorCode.AuthenticationUnavailable && request is RuntimeRequest.DisableTravelMode) R.string.error_master_password_wrong
						else outcome.value.code.text
					is RuntimeOutcome.Succeeded ->
						when ((outcome.value as RuntimeResponse.TravelMode).result) {
							TravelModeCommandResult.Confirmed -> null
							TravelModeCommandResult.RetryRequired -> if (request is RuntimeRequest.DisableTravelMode) R.string.travel_still_on else R.string.travel_unknown
							TravelModeCommandResult.Uncertain -> R.string.travel_unknown
						}
				}
			if (problem == null) {
				account.say(done)
				onDone()
			}
		}
	}

	override fun onCleared() = masterPassword.clearText()
}

/** Only this page says that Travel mode is on. Nothing else in the app may tell that something is missing. */
@Composable
fun TravelPage(model: TravelViewModel, isTravelling: Boolean, vaults: List<VaultProjection>, onBack: () -> Unit) {
	val problem = model.problem?.let { stringResource(it) }
	if (isTravelling)
		return SettingPage(stringResource(R.string.travel), onBack, stringResource(R.string.travel_end), model::end, if (model.isBusy) stringResource(R.string.travel_end_busy) else null) {
			SettingText(stringResource(R.string.travel_on_text))
			MasterPasswordField(model.masterPassword, problem, onDone = model::end)
		}
	val going = vaults.count { it.vaultId !in model.staying }
	SettingPage(stringResource(R.string.travel), onBack, stringResource(R.string.travel_begin), model::begin, if (model.isBusy) stringResource(R.string.travel_begin_busy) else null, isEnabled = going > 0) {
		SettingText(stringResource(R.string.travel_text))
		Staying(vaults, model.staying) { model.staying = it }
		Text(
			when (going) {
				0 -> stringResource(R.string.travel_nothing_goes)
				1 -> stringResource(R.string.travel_goes_one)
				else -> stringResource(R.string.travel_goes, going)
			},
			color = look.inkQuiet,
			style = Type.small,
		)
		if (problem != null) Problem(problem)
	}
}

@Composable
private fun Staying(vaults: List<VaultProjection>, staying: List<String>, onChange: (List<String>) -> Unit) {
	var isChoosing by remember { mutableStateOf(false) }
	NameAbove(stringResource(R.string.travel_stays)) {
		FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
			for (vault in vaults.filter { it.vaultId in staying })
				Chosen(vault.name, stringResource(R.string.vault_leave_out, vault.name), { onChange(staying - vault.vaultId) }) { VaultSign(vault) }
			Button(stringResource(R.string.vault), { isChoosing = true }, kind = ButtonKind.Quiet, sign = R.drawable.lucide_plus)
		}
	}
	if (isChoosing)
		ManyChoiceSheet(
			stringResource(R.string.travel_choose),
			vaults.map { vault -> Choice(vault.vaultId, vault.name, alias = vault.shortForm) { VaultSign(vault) } },
			staying,
			onChange,
			onLeave = { isChoosing = false },
			ask = stringResource(R.string.vault_find),
		)
}
