package com.bittery.mobile.ui.account

import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.CredentialChange
import com.bittery.mobile.core.protocol.NewPasswordStrength
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

const val SHORTEST_PASSWORD = 8

/** A master password that somebody makes up, and how good it is while they write it. */
class NewMasterPassword(private val core: CoreClient, scope: CoroutineScope) {
	val text = TextFieldState()
	private var strength by mutableStateOf<NewPasswordStrength?>(null)
	val isTooShort get() = text.text.length < SHORTEST_PASSWORD

	init {
		scope.launch {
			snapshotFlow { text.text.toString() }.collectLatest { written ->
				strength = null
				if (written.length < SHORTEST_PASSWORD) return@collectLatest
				val answer = core.request(RuntimeRequest.RatePassword(written)) as? RuntimeOutcome.Succeeded
				strength = (answer?.value as? RuntimeResponse.PasswordRated)?.strength
			}
		}
	}

	/** [atFirst] stands there before somebody writes. */
	@Composable
	fun hint(@StringRes atFirst: Int): String {
		val missing = SHORTEST_PASSWORD - text.text.length
		return when {
			text.text.isEmpty() -> stringResource(atFirst)
			missing > 0 -> stringResource(R.string.password_strength_missing, missing)
			else ->
				when (strength) {
					NewPasswordStrength.Weak -> stringResource(R.string.password_strength_weak)
					NewPasswordStrength.Fair -> stringResource(R.string.password_strength_fair)
					NewPasswordStrength.Strong -> stringResource(R.string.password_strength_strong)
					null -> " "
				}
		}
	}
}

enum class PasswordLine { Current, Next, Again }

class PasswordViewModel(core: CoreClient, private val account: AccountViewModel) : ViewModel() {
	val current = TextFieldState()
	val next = NewMasterPassword(core, viewModelScope)
	val again = TextFieldState()
	var problem by mutableStateOf<Pair<PasswordLine, Int>?>(null)
		private set
	var isSaving by mutableStateOf(false)
		private set

	init {
		viewModelScope.launch { snapshotFlow { listOf(current, next.text, again).map { it.text.toString() } }.drop(1).collect { problem = null } }
	}

	private fun fail(line: PasswordLine, @StringRes text: Int): Boolean {
		problem = line to text
		return false
	}

	/** Answers whether the new one counts. A new sheet waits then, because the old Recovery Key has ended. */
	suspend fun save(): Boolean {
		if (isSaving) return false
		val (now, new) = current.text.toString() to next.text.text.toString()
		if (now.isEmpty()) return fail(PasswordLine.Current, R.string.password_current_missing)
		if (next.isTooShort) return fail(PasswordLine.Next, R.string.password_new_too_short)
		if (new != again.text.toString()) return fail(PasswordLine.Again, R.string.password_not_the_same)
		isSaving = true
		try {
			return when (val outcome = account.change(now, CredentialChange.MasterPassword(new), R.string.password_refused)) {
				Changed.WrongPassword -> fail(PasswordLine.Current, R.string.error_master_password_wrong)
				Changed.Unknown -> fail(PasswordLine.Next, R.string.password_unknown)
				is Changed.Refused -> fail(PasswordLine.Next, outcome.why)
				Changed.Locked -> false
				Changed.Done -> {
					account.say(R.string.password_changed)
					account.prepareNextSheet(new)
					true
				}
			}
		} finally {
			isSaving = false
		}
	}

	override fun onCleared() = listOf(current, next.text, again).forEach(TextFieldState::clearText)
}

@Composable
fun PasswordPage(model: PasswordViewModel, onBack: () -> Unit, onNewKit: () -> Unit) {
	val scope = rememberCoroutineScope()
	val save: () -> Unit = { scope.launch { if (model.save()) onNewKit() } }
	@Composable fun error(line: PasswordLine) = model.problem?.takeIf { it.first == line }?.let { stringResource(it.second) }
	SettingPage(stringResource(R.string.master_password), onBack, stringResource(R.string.password_change), save, if (model.isSaving) stringResource(R.string.password_busy) else null) {
		MasterPasswordField(model.current, error(PasswordLine.Current), label = stringResource(R.string.password_current))
		MasterPasswordField(model.next.text, error(PasswordLine.Next), label = stringResource(R.string.password_new), hint = model.next.hint(R.string.password_new_hint))
		MasterPasswordField(model.again, error(PasswordLine.Again), label = stringResource(R.string.password_again), onDone = save)
		SettingText(stringResource(R.string.setting_kit_ends))
	}
}
