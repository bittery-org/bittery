package com.bittery.mobile.ui.account

import android.content.res.Resources
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.core.protocol.AccountKeyKind
import com.bittery.mobile.core.protocol.DeviceSession
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.components.Point
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.Trouble
import com.bittery.mobile.ui.items.entry.kind
import com.bittery.mobile.ui.kit.KitPicture
import com.bittery.mobile.ui.kit.codeOf
import com.bittery.mobile.ui.kit.saveKit
import com.bittery.mobile.ui.root.goTo
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import javax.crypto.SecretKey
import kotlinx.coroutines.launch

@Composable
fun KitPage(model: KitViewModel, account: AccountViewModel, me: AccountDisplayIdentity, isTravelling: Boolean, onTravel: () -> Unit, onBack: () -> Unit) {
	// The start of the page is one step back, and from there it is left.
	val back: () -> Unit = { if (model.step == KitStep.Overview || model.step == KitStep.Check(isNew = true)) onBack() else model.goTo(KitStep.Overview) }
	BackHandler(model.step != KitStep.Overview) { if (!model.isBusy) back() }
	when (val step = model.step) {
		KitStep.Overview -> Overview(model, account, me, onBack)
		is KitStep.Check -> Check(model, step.isNew, back)
		is KitStep.Password ->
			if (step.kind == AccountKeyKind.SecretKey && isTravelling) JourneyFirst(stringResource(R.string.kit), onTravel, back)
			else
				SettingPage(
					stringResource(R.string.kit),
					back,
					stringResource(if (step.kind == AccountKeyKind.RecoveryKey) R.string.kit_new_action else R.string.outside_continue),
					{ model.prepare(step.kind) },
					if (model.isBusy) stringResource(R.string.kit_new_busy) else null,
				) {
					if (step.kind == AccountKeyKind.RecoveryKey) SettingText(stringResource(R.string.kit_new_text), stringResource(R.string.kit_new))
					else Consequences(account.devices.orEmpty().filter { !it.isCurrentSession })
					MasterPasswordField(model.masterPassword, model.problem?.let { stringResource(it) }) { model.prepare(step.kind) }
				}
		is KitStep.Sheet ->
			SheetToSave(model, account, me, step, step.sheet.kit, isSaved = step.isSaved, stringResource(R.string.kit_title_new) + ".", stringResource(R.string.kit_shown_once), back)
		is KitStep.SecretSheet ->
			SheetToSave(model, account, me, step, step.sheet.kit, isSaved = false, stringResource(R.string.secret_key_save_first), stringResource(R.string.secret_key_save_first_text), back)
		is KitStep.SecretCheck ->
			SettingPage(stringResource(R.string.kit), back, stringResource(R.string.secret_key_switch), model::switchSecretKey, if (model.isBusy) stringResource(R.string.secret_key_switch_busy) else null) {
				LastCharacters(model, stringResource(R.string.secret_key_check), stringResource(R.string.secret_key_check_text), model::switchSecretKey)
			}
		is KitStep.NoAnswer -> {
			val ask = if (step.again is KitStep.Sheet) model::makeItCount else model::switchSecretKey
			SettingPage(stringResource(R.string.kit), back, stringResource(R.string.kit_unknown_ask), ask, if (model.isBusy) stringResource(R.string.kit_unknown_busy) else null) {
				Trouble(R.drawable.lucide_wifi_off, stringResource(R.string.kit_unknown_title), stringResource(step.text))
			}
		}
	}
}

/** During a journey some Vaults are missing, and new credentials have to reach all of them. */
@Composable
fun JourneyFirst(title: String, onTravel: () -> Unit, onBack: () -> Unit) =
	SettingPage(title, onBack, stringResource(R.string.travel_to_setting), onTravel, kind = ButtonKind.Normal) { SettingText(stringResource(R.string.travel_first)) }

@Composable
private fun Overview(model: KitViewModel, account: AccountViewModel, me: AccountDisplayIdentity, onBack: () -> Unit) {
	val isMissing = account.user?.hasRecoveryKey == false
	val toNew = { model.goTo(KitStep.Password(AccountKeyKind.RecoveryKey)) }
	FormFrame(
		button = {
			if (isMissing) Button(stringResource(R.string.kit_create), toNew, kind = ButtonKind.Main, size = ButtonSize.Wide)
			else
				Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
					Text(stringResource(R.string.kit_still_there), Modifier.padding(bottom = 4.dp), style = Type.row.medium)
					Button(stringResource(R.string.kit_yes), { model.goTo(KitStep.Check(isNew = false)) }, size = ButtonSize.Wide)
					Button(stringResource(R.string.kit_no_make_new), toNew, size = ButtonSize.Wide)
				}
		},
	) {
		FormHead(stringResource(R.string.kit), onBack)
		Box(Modifier.fillMaxWidth(), Alignment.Center) { KitPicture(me.secretKeyHint) }
		Text(stringResource(R.string.kit_what))
		for ((sign, text) in listOf(R.drawable.lucide_laptop to R.string.kit_when_new_device, R.drawable.lucide_key_round to R.string.kit_when_forgotten))
			Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
				Sign(sign, Modifier.padding(top = 3.dp), 16.dp, look.inkQuiet)
				Text(stringResource(text))
			}
		if (!isMissing) Text(stringResource(R.string.kit_new_ends_old), Modifier.padding(top = 4.dp))
		Text(stringResource(R.string.kit_begins_with, me.secretKeyHint), Modifier.padding(top = 10.dp), look.inkQuiet, style = Type.small)
		Column {
			Text(stringResource(R.string.kit_key_seen), color = look.inkQuiet, style = Type.small)
			QuietLink(stringResource(R.string.kit_make_new_secret), { model.goTo(KitStep.Password(AccountKeyKind.SecretKey)) }, Modifier.offset(x = (-8).dp).padding(bottom = if (isMissing) 0.dp else 100.dp))
		}
	}
}

/** What a new Secret Key means, before anybody makes one. */
@Composable
private fun Consequences(others: List<DeviceSession>) {
	SettingText(stringResource(R.string.secret_key_new_text), stringResource(R.string.secret_key_new))
	Column(Modifier.padding(top = 4.dp)) {
		if (others.isNotEmpty()) {
			val names = LocalResources.current.deviceNames(others)
			Point(R.drawable.lucide_laptop, stringResource(if (others.size == 1) R.string.secret_key_devices_one else R.string.secret_key_devices, names), stringResource(R.string.secret_key_devices_text))
		}
		Point(R.drawable.lucide_file_text, stringResource(R.string.secret_key_old_kit), stringResource(R.string.secret_key_old_kit_text))
		Point(R.drawable.lucide_circle_check, stringResource(R.string.secret_key_stays), stringResource(R.string.secret_key_stays_text))
	}
}

@Composable
private fun Check(model: KitViewModel, isNew: Boolean, onBack: () -> Unit) =
	FormFrame(
		button = {
			Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
				Button(stringResource(R.string.kit_check), model::check, kind = ButtonKind.Main, size = ButtonSize.Wide, busy = if (model.isBusy) stringResource(R.string.kit_check_busy) else null)
				if (isNew) Button(stringResource(R.string.later), onBack, size = ButtonSize.Wide)
				else Button(stringResource(R.string.kit_not_found), { model.goTo(KitStep.Password(AccountKeyKind.RecoveryKey)) }, size = ButtonSize.Wide)
			}
		},
	) {
		FormHead(stringResource(R.string.kit), onBack)
		LastCharacters(model, stringResource(if (isNew) R.string.kit_check_title else R.string.kit_check_look), stringResource(R.string.kit_check_type), model::check)
	}

/** Whoever can write the end of the Secret Key has the sheet at hand. */
@Composable
private fun LastCharacters(model: KitViewModel, lead: String, text: String, onDone: () -> Unit) {
	SettingText(text, lead)
	LastCharactersField(model.lastCharacters, model.problem, onDone)
}

@Composable
fun LastCharactersField(state: TextFieldState, @StringRes problem: Int?, onDone: () -> Unit) =
	Field(
		state,
		stringResource(R.string.kit_check_field),
		placeholder = "·".repeat(LAST_CHARACTERS),
		error = problem?.let { stringResource(it) },
		keyboard = KeyboardOptions(KeyboardCapitalization.Characters, autoCorrectEnabled = false, imeAction = ImeAction.Go),
		writing = Type.secret,
		transformation = InputTransformation {
			val written = asCharSequence().toString()
			val fitting = written.uppercase().filter { it in 'A'..'Z' || it in '0'..'9' }.take(LAST_CHARACTERS)
			if (fitting != written) replace(0, length, fitting)
		},
		onDone = { onDone() },
	)

/** Where the person wants the sheet. Bittery keeps no copy of it. */
@Composable
fun rememberKitSaver(kit: EmergencyKit, name: String, codeOf: suspend (EmergencyKit) -> String?, onSaved: (Boolean) -> Unit): () -> Unit {
	val scope = rememberCoroutineScope()
	val files = LocalContext.current.contentResolver
	val words: Resources = LocalResources.current
	val choose = rememberLauncherForActivityResult(CreateDocument("application/pdf")) { place ->
		if (place != null) scope.launch { onSaved(files.saveKit(place, kit, name, codeOf(kit), words)) }
	}
	val file = stringResource(R.string.kit_file_name) + ".pdf"
	return { choose.launch(file) }
}

/** The keys of a new sheet, the only time they are shown. */
@Composable
private fun SheetToSave(
	model: KitViewModel,
	account: AccountViewModel,
	me: AccountDisplayIdentity,
	step: KitStep,
	kit: EmergencyKit,
	isSaved: Boolean,
	lead: String,
	text: String,
	onBack: () -> Unit,
) {
	val save = rememberKitSaver(kit, me.name, account::codeOf) { isDone -> if (isDone) model.noteSaved(step) else model.noteNotSaved() }
	val problem = model.problem
	SettingPage(
		stringResource(R.string.kit),
		onBack,
		stringResource(if (isSaved) R.string.outside_silent_retry else R.string.kit_download),
		if (isSaved) model::makeItCount else save,
		if (model.isBusy) stringResource(R.string.kit_download_busy) else null,
	) {
		SettingText(text, lead)
		KitKeys(kit)
		if (problem != null) Problem("${stringResource(R.string.kit_does_not_count)} ${stringResource(problem)}")
	}
}

@Composable
fun KitKeys(kit: EmergencyKit) {
	Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(16.dp), Arrangement.spacedBy(18.dp)) {
		for ((key, name, use) in listOf(Triple(kit.secretKey, R.string.kit_secret_key, R.string.kit_secret_key_why), Triple(kit.recoveryKey, R.string.kit_recovery_key, R.string.kit_recovery_key_why)))
			if (key != null)
				Column {
					Text(stringResource(name), color = look.inkQuiet, style = Type.small)
					Text(key, Modifier.padding(vertical = 4.dp), style = Type.secret.medium.copy(lineBreak = LineBreak.Heading))
					Text(stringResource(use), color = look.inkQuiet, style = Type.small)
				}
	}
}
