package com.bittery.mobile.ui.filling

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.PasskeyCaller
import com.bittery.mobile.core.protocol.PasskeyChoice
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.passkeys.NewPasskeyWish
import com.bittery.mobile.passkeys.PasskeyDesk
import com.bittery.mobile.passkeys.PasskeyOutcome
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.outside.Biometrics
import com.bittery.mobile.ui.outside.MainButton
import com.bittery.mobile.ui.outside.MessagePage
import com.bittery.mobile.ui.outside.OutsidePage
import com.bittery.mobile.ui.outside.PageHead
import com.bittery.mobile.ui.outside.PasswordField
import com.bittery.mobile.ui.outside.QuietLinks
import com.bittery.mobile.ui.outside.Unlock
import com.bittery.mobile.ui.outside.UnlockViewModel
import com.bittery.mobile.ui.outside.WaitingPage
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium

/** Where a new passkey goes: to a login of this website, or to a new one. */
@Composable
fun PasskeyPlaceScreen(desk: PasskeyDesk, accountId: String, caller: PasskeyCaller, wish: NewPasskeyWish, isWorking: Boolean, onCreate: (PasskeyChoice) -> Unit, onLeave: () -> Unit) {
	var places by remember { mutableStateOf<List<PasskeyChoice>?>(null) }
	var chosen by remember { mutableStateOf<PasskeyChoice?>(null) }
	var isDenied by remember { mutableStateOf(false) }
	LaunchedEffect(Unit) {
		// Those of the Account that somebody looks at come first.
		val answer = desk.places(caller, wish)
		isDenied = answer == null
		val found = answer.orEmpty().sortedByDescending { it.accountId == accountId }
		chosen = found.firstOrNull()
		places = found
	}
	BackHandler(!isWorking, onLeave)
	val all = places ?: return WaitingPage()
	if (isDenied) return PasskeyTrouble(PasskeyOutcome.Failed(RuntimeErrorCode.AccessDenied), onLeave)
	// A company can have many Vaults, so a new login is one line, and another Vault for it is a choice of its own.
	val (logins, vaults) = all.partition { it.itemId != null }
	val vault = chosen?.takeIf { it.itemId == null } ?: vaults.firstOrNull()
	var isChoosing by remember { mutableStateOf(false) }
	OutsidePage {
		PageHead(stringResource(R.string.ext_passkey_ask_create), listOf(websiteOf(caller, wish), wish.userName).filter(String::isNotEmpty).joinToString("  ·  "))
		if (all.isEmpty()) Text(stringResource(R.string.ext_passkey_ask_no_place), color = look.inkSoft)
		else
			Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
				Text(stringResource(R.string.ext_passkey_ask_place), style = Type.row.medium)
				for (login in logins) ChoiceRow(login.title.ifEmpty { stringResource(R.string.untitled) }, listOf(login.userName, login.vaultName), chosen == login) { chosen = login }
				if (vault != null) ChoiceRow(stringResource(R.string.ext_passkey_ask_new_login), listOf(vault.userName, vault.vaultName), chosen == vault) { chosen = vault }
				if (vaults.size > 1) QuietLink(stringResource(R.string.mobile_passkey_other_vault), { isChoosing = true }, isEnabled = !isWorking)
				Text(stringResource(R.string.ext_passkey_ask_after), color = look.inkSoft, style = Type.small)
			}
		MainButton(R.string.save, { chosen?.let(onCreate) }, isWorking, R.string.save, isEnabled = chosen != null)
		QuietLinks { QuietLink(stringResource(R.string.cancel), onLeave, isEnabled = !isWorking) }
	}
	if (isChoosing)
		ChoiceSheet(
			stringResource(R.string.vault),
			vaults.map { Choice(it, it.vaultName) },
			vault,
			{ chosen = it },
			onLeave = { isChoosing = false },
			ask = stringResource(R.string.vault_find),
		)
}

/** What Core checks, and not the name that the website gives itself. */
private fun websiteOf(caller: PasskeyCaller, wish: NewPasskeyWish) = wish.rpId ?: (caller as? PasskeyCaller.Browser)?.origin?.substringAfter("://").orEmpty()

/** The website wants to be sure who holds the phone. Core notes the answer by itself. */
@Composable
fun PersonQuestion(core: CoreClient, accountId: String, isNew: Boolean, onProved: () -> Unit, onLeave: () -> Unit) {
	val prompt = stringResource(R.string.biometric_prompt_unlock_bittery)
	val model = viewModel(rememberViewModelStoreOwner(), key = accountId) { UnlockViewModel(core, accountId, prompt, asksAtOnce = true, onOpen = { onProved() }) }
	val unlock by model.unlock.collectAsStateWithLifecycle()
	val biometrics by model.biometrics.collectAsStateWithLifecycle()
	val isWithFinger = biometrics == Biometrics.Ready && model.masterPassword.text.isEmpty()
	Question(
		title = stringResource(if (isNew) R.string.ext_passkey_ask_create else R.string.ext_passkey_ask_use),
		text = stringResource(R.string.ext_passkey_ask_verify),
		confirm = stringResource(if (isWithFinger) R.string.biometric_fingerprint else R.string.outside_continue),
		cancel = stringResource(R.string.cancel),
		onConfirm = if (isWithFinger) model::unlockWithBiometrics else model::unlock,
		onLeave = onLeave,
		busy = if (unlock is Unlock.Working) stringResource(R.string.unlock_busy) else null,
	) {
		PasswordField(model, isPaused = unlock is Unlock.Paused)
		(unlock as? Unlock.Refused)?.let { Problem(stringResource(it.problem), Modifier.padding(top = 8.dp)) }
		if (unlock is Unlock.Paused) Problem(stringResource(R.string.unlock_pause), Modifier.padding(top = 8.dp))
	}
}

@Composable
fun PasskeyTrouble(outcome: PasskeyOutcome, onLeave: () -> Unit) {
	BackHandler(onBack = onLeave)
	val text =
		when {
			outcome == PasskeyOutcome.Exists -> R.string.mobile_passkey_exists
			outcome is PasskeyOutcome.Failed && outcome.code == RuntimeErrorCode.AccessDenied -> R.string.mobile_passkey_denied
			else -> R.string.save_failed
		}
	MessagePage(R.drawable.lucide_key_round, R.string.mobile_passkey_title, text) { Button(stringResource(R.string.ui_back), onLeave, size = ButtonSize.Wide) }
}
