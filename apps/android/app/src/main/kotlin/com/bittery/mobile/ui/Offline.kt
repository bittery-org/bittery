package com.bittery.mobile.ui

import android.text.format.DateFormat
import androidx.annotation.StringRes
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.OfflineStatus
import com.bittery.mobile.platform.AndroidLocalNetwork
import com.bittery.mobile.platform.openAppSettings
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.StatusLine
import com.bittery.mobile.ui.items.LocalServerUrl
import com.bittery.mobile.ui.items.longDate
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.strong
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.util.Date

/** Above every list while the Server does not answer: how old this is, and that nothing is lost. */
@Composable
fun OfflineLine(offline: OfflineStatus?) {
	if (offline == null) return
	val state =
		offline.completeAt?.let { stateOf(it, R.string.offline_state, R.string.offline_state_day) }
			?: stringResource(R.string.offline_incomplete)
	Column(Modifier.padding(horizontal = 16.dp)) {
		StatusLine(
			R.drawable.lucide_wifi_off,
			buildAnnotatedString {
				withStyle(Type.small.strong.toSpanStyle().copy(color = look.ink)) { append(stringResource(R.string.offline)) }
				append(" $state ${stringResource(R.string.offline_changes)}")
			},
		)
		LocalNetworkClosed()
	}
}

/** The Server may be there, and only Android keeps the app away from it. */
@Composable
private fun LocalNetworkClosed() {
	val context = LocalContext.current
	val serverUrl = LocalServerUrl.current
	val lifecycle = LocalLifecycleOwner.current.lifecycle
	var isClosed by remember { mutableStateOf(false) }
	// Whoever comes back from the settings may have allowed it there.
	LaunchedEffect(serverUrl, lifecycle) {
		lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { isClosed = AndroidLocalNetwork(context).isClosedFor(serverUrl) }
	}
	if (!isClosed) return
	Text(stringResource(R.string.mobile_local_network_closed), Modifier.padding(horizontal = Sizes.spacingInset), look.inkSoft, style = Type.small)
	QuietLink(stringResource(R.string.mobile_open_settings), context::openAppSettings, Modifier.padding(start = Sizes.spacingInset - 8.dp))
}

/** This Device never had anything. That must not look like an Account without Items. */
@Composable
fun NothingHereYet() =
	QuietPlace(
		R.drawable.lucide_wifi_off,
		title = stringResource(R.string.offline_nothing_title),
		text = stringResource(R.string.offline_nothing_text),
	) { LocalNetworkClosed() }

/** How old something is: "10:12", and with its day if that was not today. */
@Composable
fun stateOf(completeAt: String, @StringRes today: Int, @StringRes earlier: Int): String {
	val moment = OffsetDateTime.parse(completeAt)
	// As the phone writes it, with 12 hours or with 24.
	val time = DateFormat.getTimeFormat(LocalContext.current).format(Date.from(moment.toInstant()))
	val isToday = moment.atZoneSameInstant(ZoneId.systemDefault()).toLocalDate() == LocalDate.now()
	return if (isToday) stringResource(today, time)
	else stringResource(earlier, longDate(completeAt, LocalResources.current.configuration.locales[0]), time)
}
