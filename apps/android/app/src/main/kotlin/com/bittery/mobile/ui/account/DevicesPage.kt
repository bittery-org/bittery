package com.bittery.mobile.ui.account

import android.content.res.Resources
import android.icu.text.ListFormatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.DeviceSession
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Spinner
import com.bittery.mobile.ui.components.Trouble
import com.bittery.mobile.ui.team.agoOf
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import kotlinx.coroutines.launch

private const val LONGEST_NAME = 100

/** What the Server calls an app of Bittery. */
private val OWN_APP = Regex("(Bittery(?: Desktop)?) on (.+)")

/** The name somebody gave it. Until then the Server calls it "Firefox on Windows", in English only. */
fun Resources.nameOf(name: String?, browser: String?, system: String?): String {
	val app = name?.let(OWN_APP::matchEntire)?.destructured
	return when {
		app != null -> app.let { (own, on) -> getString(R.string.device_software, own, on) }
		browser != null && system != null && name == "$browser on $system" -> getString(R.string.device_software, browser, system)
		name.isNullOrEmpty() -> getString(R.string.device_unnamed)
		else -> name
	}
}

fun Resources.nameOf(device: DeviceSession) = nameOf(device.deviceName, device.browserName, device.osName)

private fun Resources.list(words: List<String>): String = ListFormatter.getInstance(configuration.locales[0]).format(words)

/** Each name once: "iPhone 16, Chrome on macOS (3 times) and 2 more". */
fun Resources.deviceNames(devices: List<DeviceSession>): String {
	val names = devices.groupingBy { nameOf(it) }.eachCount().map { (name, count) -> if (count == 1) name else getString(R.string.device_several, name, "$count") }
	return list(if (names.size <= 5) names else names.take(4) + getString(R.string.devices_more, "${names.size - 4}"))
}

/** "Firefox 134 on Windows" */
private fun Resources.softwareOf(device: DeviceSession): String {
	val browser = device.browserName?.let { listOfNotNull(it, device.browserVersion?.substringBefore('.')).joinToString(" ") }
	val system = device.osName
	return when {
		browser != null && system != null -> getString(R.string.device_software, browser, system)
		else ->
			browser ?: system ?: when (device.platform) {
				"desktop" -> getString(R.string.device_app_desktop)
				"extension" -> getString(R.string.device_app_extension)
				"mobile" -> getString(R.string.device_app_mobile)
				else -> getString(R.string.device_app_browser)
			}
	}
}

/** Where somebody is signed in. */
@Composable
fun DevicesPage(model: AccountViewModel, onChangePassword: () -> Unit, onBack: () -> Unit) {
	val scope = rememberCoroutineScope()
	val words = LocalResources.current
	val devices = model.devices
	var doomed by remember { mutableStateOf<DeviceSession?>(null) }
	var isSigningOut by remember { mutableStateOf(false) }
	var signedOut by remember { mutableStateOf<String?>(null) }
	FormFrame(button = { Button(stringResource(R.string.done), onBack, size = ButtonSize.Wide) }) {
		FormHead(stringResource(R.string.devices), onBack)
		if (devices == null) {
			if (model.areDevicesUnknown)
				Trouble(R.drawable.lucide_wifi_off, stringResource(R.string.devices_unknown), stringResource(R.string.devices_unknown_text)) {
					Button(stringResource(R.string.outside_silent_retry), model::load, size = ButtonSize.Big, sign = R.drawable.lucide_refresh_cw)
				}
			else Spinner()
			return@FormFrame
		}
		for (device in devices) DeviceLine(device, model) { doomed = device }
		signedOut?.let { name ->
			Notice(R.drawable.lucide_circle_check, stringResource(R.string.device_signed_out, name), stringResource(R.string.device_signed_out_text), content = {
				Text(stringResource(R.string.device_was_open), Modifier.padding(top = 8.dp), style = Type.row.medium)
				Text(stringResource(R.string.device_was_open_text), color = look.inkSoft, style = Type.small)
			}) {
				Button(stringResource(R.string.password_change), onChangePassword, size = ButtonSize.Wide)
			}
		}
			?: SettingText(stringResource(if (devices.size > 1) R.string.devices_lost else R.string.devices_nowhere_else))
	}
	doomed?.let { device ->
		val name = words.nameOf(device)
		Question(
			stringResource(R.string.device_sign_out_question, name),
			stringResource(R.string.device_sign_out),
			onConfirm = {
				isSigningOut = true
				scope.launch {
					if (model.signOut(device)) signedOut = name
					isSigningOut = false
					doomed = null
				}
			},
			onLeave = { doomed = null },
			cancel = stringResource(R.string.cancel),
			text = stringResource(R.string.device_sign_out_text),
			isDangerous = true,
			busy = if (isSigningOut) stringResource(R.string.device_sign_out_busy) else null,
		)
	}
}

@Composable
private fun DeviceLine(device: DeviceSession, model: AccountViewModel, onSignOut: () -> Unit) {
	val words = LocalResources.current
	val name = words.nameOf(device)
	var isNaming by remember { mutableStateOf(false) }
	val kind = "${device.platform} ${device.osName}".lowercase()
	val sign =
		when {
			"mobile" in kind || "android" in kind || "ios" in kind -> R.drawable.lucide_smartphone
			"windows" in kind || "linux" in kind -> R.drawable.lucide_monitor
			else -> R.drawable.lucide_laptop
		}
	val used = if (device.isCurrentSession) stringResource(R.string.device_this) else stringResource(R.string.device_last, agoOf(device.lastActiveAt))
	Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
		Sign(sign, tint = look.inkQuiet)
		Column(Modifier.weight(1f)) {
			Text(name, style = Type.row.medium)
			Text(listOfNotNull(used, words.softwareOf(device), device.ipAddress).joinToString(", "), color = look.inkQuiet, style = Type.small)
			if (!device.isCurrentSession) {
				val label = stringResource(R.string.device_sign_out_named, name)
				Button(stringResource(R.string.device_sign_out), onSignOut, Modifier.offset(x = (-12).dp).semantics { contentDescription = label }, ButtonKind.Quiet)
			}
		}
		SignButton(R.drawable.lucide_pencil, stringResource(R.string.device_rename, name), { isNaming = true })
	}
	if (isNaming) NameSheet(device, model) { isNaming = false }
}

@Composable
private fun NameSheet(device: DeviceSession, model: AccountViewModel, onLeave: () -> Unit) {
	val scope = rememberCoroutineScope()
	val words = LocalResources.current
	val name = rememberTextFieldState(device.deviceName.orEmpty())
	var isSaving by remember { mutableStateOf(false) }
	val save: () -> Unit = {
		val written = name.text.trim().toString()
		if (written.isEmpty() || written == device.deviceName) onLeave()
		else if (!isSaving) {
			isSaving = true
			scope.launch {
				val problem = model.rename(device, written)
				isSaving = false
				if (problem == null) onLeave() else model.say(words.getString(problem.text), isProblem = true)
			}
		}
	}
	BottomSheet(onLeave, isBusy = isSaving) {
		Field(
			name,
			stringResource(R.string.device_name),
			keyboard = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Done),
			transformation = InputTransformation.maxLengthTrim(LONGEST_NAME),
			onDone = { save() },
		)
		Button(stringResource(R.string.save), save, Modifier.padding(top = 14.dp), ButtonKind.Main, ButtonSize.Wide, busy = if (isSaving) stringResource(R.string.saving) else null)
	}
}
