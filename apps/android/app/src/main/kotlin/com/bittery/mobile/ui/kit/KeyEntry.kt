package com.bittery.mobile.ui.kit

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.read
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.items.entry.kind
import com.bittery.mobile.ui.outside.QuietLinks
import com.bittery.mobile.ui.outside.nameOfServer
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** What of a kit does not fit what the person said, and its key. */
class OtherKit(val key: String, val email: String?, val server: String?)

/** What stands in a code or a file, if it is a kit. */
suspend fun CoreClient.kitIn(text: String): EmergencyKit? =
	((request(RuntimeRequest.ReadEmergencyKit(text)) as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.EmergencyKitRead)?.kit

/** A key of the Emergency Kit: typed, from its file or with the camera. The other key on the sheet is not kept. */
class KeyEntry(
	private val core: CoreClient,
	val kind: PrintedKey,
	private val scope: CoroutineScope,
	/** What the person said before. A kit for something else is not used without a question. */
	val email: () -> String,
	val serverUrl: () -> String,
) {
	val text = TextFieldState()

	@get:StringRes
	var problem by mutableStateOf<Int?>(null)

	/** It waits for an answer. */
	var otherKit by mutableStateOf<OtherKit?>(null)
		private set
	var isReading by mutableStateOf(false)
		private set

	init {
		// What was wrong is no longer said once somebody corrects it.
		scope.launch { snapshotFlow { text.text.toString() }.drop(1).collect { problem = null } }
	}

	/** Finds a slip before anything is sent. */
	fun isRight(): Boolean {
		val key = text.text.toString()
		problem =
			when {
				kind == PrintedKey.Secret && key.startsWith(PrintedKey.Recovery.prefix) -> R.string.sign_in_key_other
				kind == PrintedKey.Recovery && key.startsWith(PrintedKey.Secret.prefix) -> R.string.recover_key_other
				kind.missing(key) > 0 -> return false
				!kind.hasOnlyItsSigns(key) -> R.string.key_mistyped
				else -> null
			}
		return problem == null
	}

	/** From the camera. Answers whether [code] is a kit. */
	suspend fun readCode(code: String): Boolean {
		take(core.kitIn(code) ?: return false)
		return true
	}

	/** From a file. [read] gives the text that Bittery put into it. */
	fun readFile(read: suspend () -> String?) {
		isReading = true
		problem = null
		scope.launch {
			try {
				val found = read()
				if (found == null || !readCode(found)) problem = R.string.kit_read_no_kit
			} finally {
				isReading = false
			}
		}
	}

	/** Takes the key of a kit that does not fit, or leaves it. */
	fun answerOtherKit(isWanted: Boolean) {
		val other = otherKit ?: return
		otherKit = null
		if (isWanted) text.setTextAndPlaceCursorAtEnd(other.key)
	}

	private fun take(kit: EmergencyKit) {
		val isSecret = kind == PrintedKey.Secret
		val key = if (isSecret) kit.secretKey else kit.recoveryKey
		if (key == null) {
			problem = if (isSecret) R.string.kit_read_no_secret else R.string.kit_read_no_recovery
			return
		}
		val otherEmail = kit.email.takeIf { it != email().lowercase() }
		val otherServer = nameOfServer(kit.serverUrl).takeIf { it != nameOfServer(serverUrl()) }
		if (otherEmail == null && otherServer == null) text.setTextAndPlaceCursorAtEnd(key)
		else otherKit = OtherKit(key, otherEmail, otherServer)
	}
}

/** Asks for a key of the kit. The way on opens once it is complete. */
@Composable
fun ColumnScope.KeyForm(
	entry: KeyEntry,
	onDone: () -> Unit,
	onBack: () -> Unit,
	/** How the key begins, if the Server says it: whoever has two kits sees which one is meant. */
	begins: String? = null,
	/** What is going on while the key is checked. */
	busy: String? = null,
	/** Where somebody goes who does not have the key any more. */
	onLost: (() -> Unit)? = null,
) {
	var isMissing by rememberSaveable { mutableStateOf(false) }
	var isScanning by rememberSaveable { mutableStateOf(false) }
	val files = LocalContext.current.contentResolver
	val pickFile = rememberLauncherForActivityResult(OpenDocument()) { file ->
		if (file != null) entry.readFile { textInKitFile(files, file) }
	}
	val isSecret = entry.kind == PrintedKey.Secret
	val missing = entry.kind.missing(entry.text.text)
	val isEmpty = entry.text.text.isEmpty()
	if (isEmpty) {
		Button(stringResource(R.string.kit_scan_sheet), { isScanning = true }, kind = ButtonKind.Main, size = ButtonSize.Wide, sign = R.drawable.lucide_camera)
		Text(stringResource(R.string.outside_or), Modifier.align(Alignment.CenterHorizontally).padding(vertical = 10.dp), color = look.inkQuiet, style = Type.small)
	}
	Field(
		entry.text,
		stringResource(if (isSecret) R.string.kit_secret_key else R.string.kit_recovery_key),
		placeholder = entry.kind.prefix,
		hint =
			when {
				isEmpty -> begins?.let { stringResource(R.string.sign_in_key_begins, it) }
				missing > 0 -> stringResource(R.string.ui_key_missing, missing)
				else -> stringResource(R.string.ui_key_complete)
			},
		error = entry.problem?.let { stringResource(it) },
		keyboard =
			KeyboardOptions(
				capitalization = KeyboardCapitalization.Characters,
				autoCorrectEnabled = false,
				// It is no word, and a keyboard must not learn it.
				keyboardType = KeyboardType.Password,
				imeAction = ImeAction.Next,
			),
		writing = Type.secret,
		transformation = GroupedKey(entry.kind),
		onDone = { onDone() },
		isEnabled = busy == null,
	)
	Button(
		stringResource(R.string.kit_open_file),
		{ pickFile.launch(arrayOf("application/pdf", "text/plain")) },
		Modifier.fillMaxWidth().padding(top = 8.dp),
		sign = R.drawable.lucide_file_up,
		isEnabled = busy == null,
		busy = if (entry.isReading) stringResource(R.string.kit_read_busy) else null,
	)
	if (!isEmpty) Button(stringResource(R.string.kit_scan), { isScanning = true }, Modifier.fillMaxWidth(), sign = R.drawable.lucide_camera, isEnabled = busy == null)
	Button(stringResource(R.string.outside_continue), onDone, Modifier.padding(top = 8.dp), ButtonKind.Main, ButtonSize.Wide, isEnabled = missing <= 0, busy = busy)
	QuietLinks {
		QuietLink(stringResource(R.string.kit_missing), { isMissing = true })
		if (onLost != null) QuietLink(stringResource(R.string.secret_key_lost), onLost, isEnabled = busy == null)
		QuietLink(stringResource(R.string.ui_back), onBack, isEnabled = busy == null)
	}
	if (isMissing)
		Question(
			title = stringResource(R.string.kit_missing_title),
			text = stringResource(if (isSecret) R.string.kit_missing_sign_in else R.string.kit_missing_recover),
			confirm = stringResource(R.string.understood),
			onConfirm = { isMissing = false },
			onLeave = { isMissing = false },
		)
	if (isScanning)
		CodeScanner(Scanned.Kit, onRead = { code -> entry.readCode(code).also { if (it) isScanning = false } }, onLeave = { isScanning = false })
	entry.otherKit?.let { OtherKitQuestion(it, entry) }
}

@Composable
private fun OtherKitQuestion(kit: OtherKit, entry: KeyEntry) {
	val texts =
		listOfNotNull(
			kit.server?.let { stringResource(R.string.kit_other_server_text, it, nameOfServer(entry.serverUrl())) },
			kit.email?.let { stringResource(R.string.kit_other_email_text, it, entry.email()) },
		)
	Question(
		title = stringResource(if (kit.server != null) R.string.kit_other_server_title else R.string.kit_other_email_title),
		text = texts.joinToString(" "),
		confirm = stringResource(R.string.kit_other_use),
		cancel = stringResource(R.string.cancel),
		onConfirm = { entry.answerOtherKit(true) },
		onLeave = { entry.answerOtherKit(false) },
	)
}
