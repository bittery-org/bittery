package com.bittery.mobile.ui.outside

import android.Manifest
import android.annotation.SuppressLint
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.platform.AndroidLocalNetwork
import com.bittery.mobile.platform.openAppSettings
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.components.rememberLeavingPageDecorator
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.kit.CodeScanner
import com.bittery.mobile.ui.kit.KeyForm
import com.bittery.mobile.ui.kit.KitPicture
import com.bittery.mobile.ui.kit.Scanned
import com.bittery.mobile.ui.kit.textInKitFile
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface
import javax.crypto.SecretKey
import kotlinx.coroutines.launch

/** Its ViewModel ends with this page, and the keys that somebody typed end with it. */
@Composable
fun SignInScreen(
	core: CoreClient,
	/** An Account that is here and only needs its Secret Key again. */
	known: AccountStatus?,
	onSignedIn: (accountId: String) -> Unit,
	/** Back to the Accounts that are here already. */
	onLeave: (() -> Unit)? = null,
	onOtherAccount: (() -> Unit)? = null,
	/** Why the Server opens the Account that was here no more. */
	refusal: RuntimeErrorCode? = null,
	/** Stands here instead of the questions while somebody makes a new master password. */
	recovery: (@Composable (Forgotten) -> Unit)? = null,
	onForgotten: () -> Unit = {},
) {
	if (onLeave != null && recovery == null) BackHandler(onBack = onLeave)
	val context = LocalContext.current.applicationContext
	val model =
		viewModel(rememberViewModelStoreOwner()) { SignInViewModel(core, known?.displayIdentity, AndroidLocalNetwork(context), onSignedIn) }
	val now by model.signIn.collectAsStateWithLifecycle()
	if (recovery != null) return recovery(model.forgotten())
	NavDisplay(
		model.steps,
		onBack = model::back,
		entryDecorators = listOf(rememberSaveableStateHolderNavEntryDecorator(), rememberLeavingPageDecorator()),
		entryProvider =
			entryProvider {
				entry(SignInStep.Server) { ServerStep(model, now, known?.waitingReason, refusal, onLeave, onOtherAccount) }
				entry(SignInStep.Email) { EmailStep(model, now) }
				entry(SignInStep.SecretKey) { SecretKeyStep(model, now, onForgotten) }
				entry(SignInStep.Password) { PasswordStep(model, now, onForgotten) }
			},
	)
}

/** Android asks without saying why, so Bittery says it first. */
@SuppressLint("InlinedApi")
@Composable
private fun LocalNetworkQuestion(onAnswer: (isAllowed: Boolean) -> Unit) {
	val ask = rememberLauncherForActivityResult(RequestPermission(), onAnswer)
	Question(
		stringResource(R.string.mobile_local_network_title),
		stringResource(R.string.mobile_local_network_allow),
		onConfirm = { ask.launch(Manifest.permission.ACCESS_LOCAL_NETWORK) },
		onLeave = { onAnswer(false) },
		cancel = stringResource(R.string.cancel),
		text = stringResource(R.string.mobile_local_network_text),
	)
}

/** One question, its field, and the button below it. */
@Composable
private fun Step(
	step: SignInStep,
	now: SignIn,
	@StringRes title: Int,
	text: String,
	sheet: (@Composable () -> Unit)? = null,
	content: @Composable ColumnScope.() -> Unit,
) {
	OutsidePage(now.serverUrl, sheet = sheet) {
		PageHead(stringResource(title), text, step = step.ordinal + 1 to SignInStep.entries.size)
		content()
	}
}

/** The first question of an app that did not come from a Server: where is it? */
@Composable
private fun ServerStep(
	model: SignInViewModel,
	now: SignIn,
	why: AccountWaitingReason?,
	refusal: RuntimeErrorCode?,
	onLeave: (() -> Unit)?,
	onOtherAccount: (() -> Unit)?,
) {
	// Another Device or the Team ended this one. The person did nothing here, so the page says what happened.
	val (title, text) =
		if (refusal != null) R.string.signed_out_title to refusal.text
		else when (why) {
			AccountWaitingReason.DeviceSignedOut -> R.string.signed_out_title to R.string.signed_out_text
			AccountWaitingReason.RemovedFromTeam -> R.string.left_team_title to R.string.left_team_text
			AccountWaitingReason.AccountDeleted -> R.string.gone_account_title to R.string.gone_account_text
			AccountWaitingReason.ServerClosed -> R.string.closed_title to R.string.closed_text_refused
			else -> R.string.server_step_title to R.string.server_step_text
		}
	var isReading by remember { mutableStateOf(false) }
	var isScanning by rememberSaveable { mutableStateOf(false) }
	val files = LocalContext.current.contentResolver
	val pickFile = rememberLauncherForActivityResult(OpenDocument()) { file ->
		if (file != null) model.readAddressFile { textInKitFile(files, file) }
	}
	Step(SignInStep.Server, now, title, stringResource(text)) {
		Field(
			model.address,
			stringResource(R.string.server_step_address),
			placeholder = stringResource(R.string.server_step_placeholder),
			error = now.problem?.let { stringResource(it) },
			isEnabled = !now.isWorking,
			keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
			onDone = { model.next() },
		)
		if (now.needsConsent) PlainHttpConsent(now.allowsPlainHttp, model::allowPlainHttp)
		MainButton(
			R.string.outside_continue,
			model::next,
			now.isWorking,
			R.string.server_step_busy,
			isEnabled = !now.needsConsent || now.allowsPlainHttp,
		)
		if (now.asksForLocalNetwork) LocalNetworkQuestion(model::answerLocalNetwork)
		val context = LocalContext.current
		QuietLinks {
			if (now.isLocalNetworkRefused) QuietLink(stringResource(R.string.mobile_open_settings), context::openAppSettings)
			QuietLink(stringResource(R.string.server_step_from_kit), { isReading = true }, isEnabled = !now.isWorking)
			if (onLeave != null) QuietLink(stringResource(R.string.ui_back), onLeave)
			if (onOtherAccount != null) QuietLink(stringResource(R.string.unlock_other_account), onOtherAccount)
		}
	}
	if (isReading)
		KitSheet(onScan = { isScanning = true }, onFile = { pickFile.launch(arrayOf("application/pdf", "text/plain")) }, onLeave = { isReading = false })
	if (isScanning)
		CodeScanner(Scanned.Kit, onRead = { code -> model.readAddress(code).also { if (it) isScanning = false } }, onLeave = { isScanning = false })
}

/** With the camera or from the file that Bittery has made. */
@Composable
private fun KitSheet(onScan: () -> Unit, onFile: () -> Unit, onLeave: () -> Unit) {
	BottomSheet(onLeave) {
		Text(stringResource(R.string.server_step_from_kit), Modifier.padding(start = 10.dp, bottom = 8.dp).semantics { heading() }, style = Type.lead)
		SheetEntry(R.drawable.lucide_camera, R.string.kit_scan_sheet, {
			onLeave()
			onScan()
		})
		SheetEntry(R.drawable.lucide_file_up, R.string.kit_open_file, {
			onLeave()
			onFile()
		})
	}
}

@Composable
private fun PlainHttpConsent(isAllowed: Boolean, onChange: (Boolean) -> Unit) {
	Row(
		Modifier.padding(top = 12.dp)
			.surface(Shapes.inner, look.quiet)
			.clip(Shapes.inner)
			.toggleable(isAllowed, role = Role.Switch, onValueChange = onChange)
			.padding(horizontal = 16.dp, vertical = 12.dp),
		Arrangement.spacedBy(12.dp),
	) {
		Column(Modifier.weight(1f)) {
			Text(stringResource(R.string.auth_insecure_http_confirmation_label), style = Type.row.medium)
			Text(
				stringResource(R.string.auth_insecure_http_confirmation_description),
				color = look.inkSoft,
				style = Type.small,
			)
		}
		Switch(isAllowed, Modifier.padding(top = 2.dp))
	}
}

@Composable
private fun EmailStep(model: SignInViewModel, now: SignIn) {
	Step(SignInStep.Email, now, R.string.sign_in_title, stringResource(R.string.sign_in_text)) {
		Field(
			model.email,
			stringResource(R.string.sign_in_email),
			error = now.problem?.let { stringResource(it) },
			keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Email, imeAction = ImeAction.Next),
			onDone = { model.next() },
		)
		MainButton(R.string.outside_continue, model::next, now.isWorking, R.string.outside_waiting)
		QuietLinks { QuietLink(stringResource(R.string.server_step_other), model::back) }
		Text(
			stringResource(R.string.sign_in_no_account),
			Modifier.padding(top = 8.dp),
			color = look.inkQuiet,
			style = Type.row,
		)
	}
}

@Composable
private fun SecretKeyStep(model: SignInViewModel, now: SignIn, onForgotten: () -> Unit) =
	Step(SignInStep.SecretKey, now, R.string.sign_in_key_title, stringResource(R.string.sign_in_key_text), sheet = { KitPicture(now.keyBegins) }) {
		KeyForm(model.secretKey, onDone = model::next, onBack = model::back, begins = now.keyBegins, onLost = onForgotten)
	}

@Composable
private fun PasswordStep(model: SignInViewModel, now: SignIn, onForgotten: () -> Unit) {
	val text = stringResource(R.string.sign_in_password_text, model.writtenEmail())
	Step(SignInStep.Password, now, R.string.sign_in_password_title, text) {
		Field(
			model.masterPassword,
			stringResource(R.string.master_password),
			error = now.problem?.let { stringResource(it) },
			isSecret = true,
			isEnabled = !now.isWorking,
			keyboard = KeyboardOptions(imeAction = ImeAction.Go),
			onDone = { model.next() },
		)
		MainButton(R.string.sign_in_action, model::next, now.isWorking, R.string.sign_in_busy)
		QuietLinks {
			QuietLink(stringResource(R.string.master_password_forgot), onForgotten, isEnabled = !now.isWorking)
			QuietLink(stringResource(R.string.ui_back), model::back, isEnabled = !now.isWorking)
		}
	}
}
