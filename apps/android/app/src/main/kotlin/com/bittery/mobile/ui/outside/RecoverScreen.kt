package com.bittery.mobile.ui.outside

import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.ui.account.CODE_LENGTH
import com.bittery.mobile.ui.account.CodeField
import com.bittery.mobile.ui.account.KitKeys
import com.bittery.mobile.ui.account.KitStep
import com.bittery.mobile.ui.account.LastCharactersField
import com.bittery.mobile.ui.account.MasterPasswordField
import com.bittery.mobile.ui.account.rememberKitSaver
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.Trouble
import com.bittery.mobile.ui.components.rememberLeavingPageDecorator
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.kit.KeyForm
import com.bittery.mobile.ui.kit.KitPicture
import com.bittery.mobile.ui.kit.PrintedKey
import com.bittery.mobile.ui.kit.codeOf
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.CoroutineScope

/** Forgot the master password. Whoever has the kit makes a new one, and nothing of the Account is lost. */
@Composable
fun RecoverScreen(core: CoreClient, scope: CoroutineScope, who: Forgotten, onLeave: () -> Unit, onDone: (accountId: String?) -> Unit) {
	val model = viewModel(rememberViewModelStoreOwner()) { RecoverViewModel(core, who, scope, onLeave, onDone) }
	if (!model.sendsMail) {
		BackHandler(onBack = onLeave)
		return MessagePage(R.drawable.lucide_mail, R.string.recover_no_mail_title, R.string.recover_no_mail_text) {
			Button(stringResource(R.string.ui_back), onLeave, size = ButtonSize.Wide)
		}
	}
	BackHandler(model.steps.size == 1, model::back)
	NavDisplay(
		model.steps,
		onBack = model::back,
		entryDecorators = listOf(rememberSaveableStateHolderNavEntryDecorator(), rememberLeavingPageDecorator()),
		entryProvider =
			entryProvider {
				entry(RecoverStep.Email) { EmailStep(model, who.serverUrl) }
				entry(RecoverStep.Code) { CodeStep(model, who.serverUrl) }
				entry(RecoverStep.RecoveryKey) {
					Step(RecoverStep.RecoveryKey, who.serverUrl, R.string.recover_key_title, stringResource(R.string.recover_key_text), sheet = { KitPicture(null, asked = PrintedKey.Recovery) }) {
						KeyForm(model.recoveryKey, onDone = model::checkKey, onBack = model::back, busy = if (model.isWorking) stringResource(R.string.recover_key_busy) else null)
					}
				}
				entry(RecoverStep.Password) { PasswordStep(model, who.serverUrl) }
				entry(RecoverStep.Kit) { model.kit?.let { KitStep(model, it, rememberSaver(core, model, it)) } }
				entry(RecoverStep.Check) { model.kit?.let { CheckStep(model, rememberSaver(core, model, it)) } }
			},
	)
}

@Composable
private fun rememberSaver(core: CoreClient, model: RecoverViewModel, kit: EmergencyKit) = rememberKitSaver(kit, kit.email, core::codeOf, model::noteSaved)

@Composable
private fun Step(
	step: RecoverStep,
	serverUrl: String?,
	@StringRes title: Int,
	text: String,
	sheet: (@Composable () -> Unit)? = null,
	before: @Composable ColumnScope.() -> Unit = {},
	content: @Composable ColumnScope.() -> Unit,
) =
	OutsidePage(serverUrl, sheet = sheet) {
		before()
		PageHead(stringResource(title), text, step = step.number to RecoverStep.Check.number)
		content()
	}

@Composable
private fun EmailStep(model: RecoverViewModel, serverUrl: String) =
	Step(
		RecoverStep.Email,
		serverUrl,
		R.string.master_password_forgot,
		stringResource(R.string.recover_email_text),
		before = { model.ended?.let { Trouble(R.drawable.lucide_circle_alert, stringResource(it.title), stringResource(it.text), Modifier.padding(bottom = 24.dp)) } },
	) {
		Field(
			model.email,
			stringResource(R.string.sign_in_email),
			error = model.problem?.let { stringResource(it) },
			isEnabled = !model.isWorking,
			keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Email, imeAction = ImeAction.Go),
			onDone = { model.sendCode() },
		)
		MainButton(R.string.recover_email_action, model::sendCode, model.isWorking, R.string.recover_email_busy)
		QuietLinks { QuietLink(stringResource(R.string.ui_back), model::back, isEnabled = !model.isWorking) }
	}

@Composable
private fun CodeStep(model: RecoverViewModel, serverUrl: String) =
	Step(RecoverStep.Code, serverUrl, R.string.recover_code_title, stringResource(R.string.recover_code_text, model.address())) {
		CodeField(
			model.code,
			model.problem?.let { stringResource(it) },
			hint = if (model.isSentAgain) stringResource(R.string.recover_code_sent_again) else null,
			onDone = model::checkCode,
		)
		MainButton(R.string.outside_continue, model::checkCode, model.isWorking, R.string.recover_code_busy, isEnabled = model.code.text.length == CODE_LENGTH)
		QuietLinks {
			QuietLink(stringResource(R.string.recover_code_again), model::sendAgain, isEnabled = !model.isWorking)
			QuietLink(stringResource(R.string.ui_back), model::back, isEnabled = !model.isWorking)
		}
	}

@Composable
private fun PasswordStep(model: RecoverViewModel, serverUrl: String) =
	Step(RecoverStep.Password, serverUrl, R.string.recover_password_title, stringResource(R.string.recover_password_text)) {
		MasterPasswordField(model.password.text, model.problem?.let { stringResource(it) }, hint = model.password.hint(R.string.password_strength_least))
		// Nobody can look at a hidden field, so a slip has to be found in another way.
		MasterPasswordField(
			model.again,
			if (model.isNotTheSame) stringResource(R.string.password_not_the_same) else null,
			Modifier.padding(top = 12.dp),
			stringResource(R.string.password_again),
			onDone = model::takePassword,
		)
		Button(stringResource(R.string.outside_continue), model::takePassword, Modifier.padding(top = 12.dp), ButtonKind.Main, ButtonSize.Wide)
		QuietLinks { QuietLink(stringResource(R.string.ui_back), model::back) }
	}

/** The only time that the new keys are shown. */
@Composable
private fun KitStep(model: RecoverViewModel, kit: EmergencyKit, onSave: () -> Unit) =
	Step(RecoverStep.Kit, null, R.string.kit_title_new, stringResource(R.string.kit_text_new)) {
		KitKeys(kit)
		model.problem?.let { Problem(stringResource(it)) }
		Button(stringResource(R.string.kit_download), onSave, Modifier.padding(top = 16.dp), ButtonKind.Main, ButtonSize.Wide, R.drawable.lucide_download)
		Text(stringResource(R.string.kit_note), Modifier.padding(top = 12.dp), color = look.inkQuiet, style = Type.small)
		QuietLinks { QuietLink(stringResource(R.string.ui_back), model::back) }
	}

@Composable
private fun CheckStep(model: RecoverViewModel, onSaveAgain: () -> Unit) =
	Step(RecoverStep.Check, null, R.string.kit_check_title, stringResource(R.string.kit_check_text)) {
		LastCharactersField(model.lastCharacters, model.problem, model::check)
		MainButton(R.string.kit_open, model::check, model.isWorking, R.string.recover_password_busy)
		QuietLinks {
			QuietLink(stringResource(R.string.kit_download_again), onSaveAgain, isEnabled = !model.isWorking)
			QuietLink(stringResource(R.string.later), model::checkLater, isEnabled = !model.isWorking)
		}
	}
