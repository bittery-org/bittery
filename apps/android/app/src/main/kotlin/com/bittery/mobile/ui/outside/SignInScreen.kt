package com.bittery.mobile.ui.outside

import android.Manifest
import android.annotation.SuppressLint
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.ui.NavDisplay
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.platform.AndroidLocalNetwork
import com.bittery.mobile.platform.openAppSettings
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.kit.CodeScanner
import com.bittery.mobile.ui.kit.GroupedKey
import com.bittery.mobile.ui.kit.KitPicture
import com.bittery.mobile.ui.kit.PrintedKey
import com.bittery.mobile.ui.kit.Scanned
import com.bittery.mobile.ui.kit.textInKitFile
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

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
) {
	if (onLeave != null) BackHandler(onBack = onLeave)
	val context = LocalContext.current.applicationContext
	val model =
		viewModel(rememberViewModelStoreOwner()) { SignInViewModel(core, known?.displayIdentity, AndroidLocalNetwork(context), onSignedIn) }
	val now by model.signIn.collectAsStateWithLifecycle()
	NavDisplay(
		model.steps,
		onBack = model::back,
		entryProvider =
			entryProvider {
				entry(SignInStep.Server) { ServerStep(model, now, known?.waitingReason, refusal, onLeave, onOtherAccount) }
				entry(SignInStep.Email) { EmailStep(model, now) }
				entry(SignInStep.SecretKey) { SecretKeyStep(model, now) }
				entry(SignInStep.Password) { PasswordStep(model, now) }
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

@Composable
private fun MainButton(@StringRes text: Int, now: SignIn, @StringRes busy: Int, isEnabled: Boolean = true, onClick: () -> Unit) {
	Button(
		stringResource(text),
		onClick,
		Modifier.padding(top = 12.dp),
		ButtonKind.Main,
		ButtonSize.Wide,
		isEnabled = isEnabled,
		busy = if (now.isWorking) stringResource(busy) else null,
	)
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
			now,
			R.string.server_step_busy,
			isEnabled = !now.needsConsent || now.allowsPlainHttp,
			onClick = model::next,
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
		MainButton(R.string.outside_continue, now, R.string.outside_waiting, onClick = model::next)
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
private fun SecretKeyStep(model: SignInViewModel, now: SignIn) {
	var isMissing by rememberSaveable { mutableStateOf(false) }
	var isScanning by rememberSaveable { mutableStateOf(false) }
	val files = LocalContext.current.contentResolver
	val pickFile = rememberLauncherForActivityResult(OpenDocument()) { file ->
		if (file != null) model.readFile { textInKitFile(files, file) }
	}
	val missing = PrintedKey.Secret.missing(model.secretKey.text)
	Step(
		SignInStep.SecretKey,
		now,
		R.string.sign_in_key_title,
		stringResource(R.string.sign_in_key_text),
		sheet = { KitPicture(now.keyBegins) },
	) {
		val isEmpty = model.secretKey.text.isEmpty()
		if (isEmpty) {
			Button(
				stringResource(R.string.kit_scan_sheet),
				{ isScanning = true },
				kind = ButtonKind.Main,
				size = ButtonSize.Wide,
				sign = R.drawable.lucide_camera,
			)
			Text(
				stringResource(R.string.outside_or),
				Modifier.align(Alignment.CenterHorizontally).padding(vertical = 10.dp),
				color = look.inkQuiet,
				style = Type.small,
			)
		}
		Field(
			model.secretKey,
			stringResource(R.string.kit_secret_key),
			placeholder = PrintedKey.Secret.prefix,
			hint =
				when {
					isEmpty -> now.keyBegins?.let { stringResource(R.string.sign_in_key_begins, it) }
					missing > 0 -> stringResource(R.string.ui_key_missing, missing)
					else -> stringResource(R.string.ui_key_complete)
				},
			error = now.problem?.let { stringResource(it) },
			keyboard =
				KeyboardOptions(
					capitalization = KeyboardCapitalization.Characters,
					autoCorrectEnabled = false,
					// It is no word, and a keyboard must not learn it.
					keyboardType = KeyboardType.Password,
					imeAction = ImeAction.Next,
				),
			writing = Type.secret,
			transformation = GroupedKey(PrintedKey.Secret),
			onDone = { model.next() },
		)
		Button(
			stringResource(R.string.kit_open_file),
			{ pickFile.launch(arrayOf("application/pdf", "text/plain")) },
			Modifier.fillMaxWidth().padding(top = 8.dp),
			sign = R.drawable.lucide_file_up,
			busy = if (now.isWorking) stringResource(R.string.kit_read_busy) else null,
		)
		if (!isEmpty)
			Button(stringResource(R.string.kit_scan), { isScanning = true }, Modifier.fillMaxWidth(), sign = R.drawable.lucide_camera)
		Button(
			stringResource(R.string.outside_continue),
			model::next,
			Modifier.padding(top = 8.dp),
			ButtonKind.Main,
			ButtonSize.Wide,
			isEnabled = missing <= 0,
		)
		QuietLinks {
			QuietLink(stringResource(R.string.kit_missing), { isMissing = true })
			QuietLink(stringResource(R.string.ui_back), model::back)
		}
	}
	if (isMissing)
		Question(
			title = stringResource(R.string.kit_missing_title),
			text = stringResource(R.string.kit_missing_sign_in),
			confirm = stringResource(R.string.understood),
			onConfirm = { isMissing = false },
			onLeave = { isMissing = false },
		)
	if (isScanning)
		CodeScanner(Scanned.Kit, onRead = { code -> model.readCode(code).also { if (it) isScanning = false } }, onLeave = { isScanning = false })
	now.otherKit?.let { OtherKitQuestion(it, model, now) }
}

@Composable
private fun OtherKitQuestion(kit: OtherKit, model: SignInViewModel, now: SignIn) {
	val texts =
		listOfNotNull(
			kit.server?.let { stringResource(R.string.kit_other_server_text, it, nameOfServer(now.serverUrl.orEmpty())) },
			kit.email?.let { stringResource(R.string.kit_other_email_text, it, model.writtenEmail()) },
		)
	Question(
		title = stringResource(if (kit.server != null) R.string.kit_other_server_title else R.string.kit_other_email_title),
		text = texts.joinToString(" "),
		confirm = stringResource(R.string.kit_other_use),
		cancel = stringResource(R.string.cancel),
		onConfirm = { model.answerOtherKit(true) },
		onLeave = { model.answerOtherKit(false) },
	)
}

@Composable
private fun PasswordStep(model: SignInViewModel, now: SignIn) {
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
		MainButton(R.string.sign_in_action, now, R.string.sign_in_busy, onClick = model::next)
		QuietLinks { QuietLink(stringResource(R.string.ui_back), model::back, isEnabled = !now.isWorking) }
	}
}
