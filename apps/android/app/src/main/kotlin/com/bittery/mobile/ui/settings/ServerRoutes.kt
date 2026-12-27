package com.bittery.mobile.ui.settings

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import com.bittery.mobile.R
import com.bittery.mobile.platform.AndroidLocalNetwork
import com.bittery.mobile.platform.openAppSettings
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.kit.CodeScanner
import com.bittery.mobile.ui.kit.Scanned
import com.bittery.mobile.ui.outside.LocalNetworkQuestion
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.launch

@Composable
internal fun ServerRoutes(model: SettingsViewModel, routes: List<String>, settings: DeviceSettings) {
	val busy = settings.isCheckingRoute
	val context = LocalContext.current
	val scope = rememberCoroutineScope()
	val messages = LocalMessages.current
	val removed = stringResource(R.string.private_route_removed)
	val verified = stringResource(R.string.private_route_verified)
	// A pasted link can contain the door. Never put it in saved state.
	val address = remember(model) { TextFieldState() }
	var scanning by remember { mutableStateOf(false) }
	var asking by remember(model) { mutableStateOf<String?>(null) }
	var refused by remember { mutableStateOf(false) }
	fun change(origin: String, remove: Boolean) {
		scope.launch {
			if (model.changeRoute(origin, remove)) {
				if (!remove) address.setTextAndPlaceCursorAtEnd("")
				messages.say(Message(if (remove) removed else verified))
			}
		}
	}
	Text(stringResource(R.string.private_routes_text), color = look.inkSoft, style = Type.small)
	for (route in routes) {
		Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
			Text(route, Modifier.weight(1f), style = Type.small)
			QuietLink(stringResource(R.string.private_route_remove), { change(route, true) }, isEnabled = !busy)
		}
	}
	if (routes.size >= 4) {
		Text(stringResource(R.string.private_route_limit), color = look.inkSoft, style = Type.small)
		return
	}
	Field(
		address,
		stringResource(R.string.server_step_address),
		placeholder = stringResource(R.string.private_route_example),
		error = if (settings.routeInvalid) stringResource(R.string.private_route_invalid) else null,
		isEnabled = !busy,
		isSecret = '#' in address.text,
		keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri),
	)
	QuietLink(stringResource(R.string.kit_scan), { scanning = true }, isEnabled = !busy)
	Button(
		stringResource(R.string.private_route_check),
		onClick = {
			scope.launch {
				val text = address.text.toString()
				val candidate = model.prepareRoute(text, AndroidLocalNetwork(context)) ?: return@launch
				if (candidate.needsPermission) asking = candidate.address else change(candidate.address, false)
			}
		},
		isEnabled = !busy && address.text.isNotBlank(),
		busy = if (busy) stringResource(R.string.server_step_busy) else null,
	)
	asking?.let { candidate ->
		LocalNetworkQuestion { allowed ->
			asking = null
			refused = !allowed
			if (allowed) change(candidate, false)
		}
	}
	if (refused) QuietLink(stringResource(R.string.mobile_open_settings), context::openAppSettings)
	if (scanning) {
		CodeScanner(
			Scanned.Server,
			onRead = { code ->
				val candidate = model.scannedRoute(code)
				if (candidate != null) {
					address.setTextAndPlaceCursorAtEnd(candidate)
					scanning = false
				}
				candidate != null
			},
			onLeave = { scanning = false },
		)
	}
}
