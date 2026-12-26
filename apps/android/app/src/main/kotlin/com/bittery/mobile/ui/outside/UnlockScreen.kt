package com.bittery.mobile.ui.outside

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Placeholder
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.saysOnlyDots
import com.bittery.mobile.ui.stateOf
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import java.time.LocalTime

/** A longer pause is shown in minutes. */
private const val SHOWN_IN_SECONDS = 90

/** Somebody Bittery knows. The list sleeps below. */
@Composable
fun UnlockScreen(core: CoreClient, account: AccountStatus, asksAtOnce: Boolean, onOpen: (masterPassword: String?) -> Unit, onRefused: (RuntimeErrorCode) -> Unit, onOtherAccount: () -> Unit, onForgotten: () -> Unit) {
	val prompt = stringResource(R.string.biometric_prompt_unlock_bittery)
	// It ends with this page, and what somebody typed ends with it.
	val model =
		viewModel(rememberViewModelStoreOwner(), key = account.accountId) { UnlockViewModel(core, account.accountId, prompt, asksAtOnce, onOpen, onRefused) }
	LaunchedEffect(model, account.waitingReason) { model.isSessionOver = account.waitingReason == AccountWaitingReason.ReauthenticationRequired }
	val biometrics by model.biometrics.collectAsStateWithLifecycle()
	val unlock by model.unlock.collectAsStateWithLifecycle()
	val name = account.displayIdentity?.let { it.name.ifEmpty { it.email } }.orEmpty()
	val isPaused = unlock is Unlock.Paused
	// Whoever has begun to write wants to send what they wrote.
	val isWithFinger = biometrics == Biometrics.Ready && unlock !is Unlock.Refused && model.masterPassword.text.isEmpty()
	val height = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.height.toDp() }
	// Large text needs the place where the list sleeps.
	val hasRoom = LocalDensity.current.fontScale <= 1.3f
	OutsidePage(
		account.displayIdentity?.serverUrl,
		behind = {
			if (hasRoom) SleepingRows(Modifier.padding(start = 32.dp, top = height * 0.62f, end = 32.dp).fillMaxSize())
		},
	) {
		Column(
			Modifier.fillMaxWidth().padding(top = (height * 0.14f - 84.dp).coerceAtLeast(0.dp)),
			horizontalAlignment = Alignment.CenterHorizontally,
		) {
			Avatar(name, Modifier.padding(bottom = 20.dp), 72.dp, Type.title)
			Text(greeting(name), Modifier.semantics { heading() }, textAlign = TextAlign.Center, style = Type.hero)
			Said(unlock, account, biometrics, isWithFinger)
			PasswordField(model, isPaused)
			Button(
				stringResource(if (isWithFinger) R.string.biometric_fingerprint else R.string.unlock_action),
				if (isWithFinger) model::unlockWithBiometrics else model::unlock,
				Modifier.padding(top = 12.dp),
				ButtonKind.Main,
				ButtonSize.Wide,
				if (isWithFinger) R.drawable.lucide_fingerprint_pattern else null,
				isEnabled = !isPaused,
				busy = if (unlock is Unlock.Working) stringResource(R.string.unlock_busy) else null,
			)
			QuietLinks(Modifier.padding(top = 2.dp), Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally)) {
				QuietLink(stringResource(R.string.unlock_other_account), onOtherAccount)
				QuietLink(stringResource(R.string.master_password_forgot), onForgotten)
			}
		}
	}
}

/** One line under the name: that it is locked, or what went wrong. */
@Composable
private fun Said(unlock: Unlock, account: AccountStatus, biometrics: Biometrics, isWithFinger: Boolean) {
	val way = stringResource(R.string.biometric_fingerprint)
	val refused = unlock as? Unlock.Refused
	val text =
		when (unlock) {
			is Unlock.Refused -> stringResource(unlock.problem)
			is Unlock.Paused -> stringResource(R.string.unlock_pause)
			Unlock.Rested -> stringResource(R.string.unlock_pause_over)
			else ->
				when {
					account.waitingReason == AccountWaitingReason.ReauthenticationRequired -> stringResource(R.string.unlock_session_ended)
					biometrics == Biometrics.PasswordDue -> stringResource(R.string.unlock_password_due, way)
					isWithFinger -> stringResource(R.string.unlock_biometric_text, way)
					else ->
						account.offline?.completeAt?.let { stateOf(it, R.string.unlock_offline, R.string.unlock_offline_day) }
							?: stringResource(R.string.unlock_locked)
				}
		}
	val color = if (refused != null || unlock is Unlock.Paused) look.dangerInk else look.inkQuiet
	val style = Type.row.copy(lineBreak = LineBreak.Heading, textAlign = TextAlign.Center)
	Column(
		Modifier.padding(top = 4.dp, bottom = 28.dp).heightIn(min = 22.dp),
		horizontalAlignment = Alignment.CenterHorizontally,
	) {
		// A new element each time, so that TalkBack reads the same sentence twice.
		key(refused?.times) {
			Text(text, Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, color, style = style)
		}
		// Not part of what is read out, or TalkBack would count along.
		if (unlock is Unlock.Paused)
			Text(
				if (unlock.secondsLeft > SHOWN_IN_SECONDS)
					stringResource(R.string.unlock_pause_minutes, (unlock.secondsLeft + 59) / 60)
				else stringResource(R.string.unlock_pause_seconds, unlock.secondsLeft),
				color = color,
				style = style,
			)
	}
}

@Composable
fun PasswordField(model: UnlockViewModel, isPaused: Boolean) {
	val label = stringResource(R.string.master_password)
	BasicSecureTextField(
		model.masterPassword,
		Modifier.fillMaxWidth()
			.alpha(if (isPaused) 0.5f else 1f)
			.surface(Shapes.round, look.well, look.shadowWell)
			.semantics {
				contentDescription = label
				saysOnlyDots(model.masterPassword)
			},
		enabled = !isPaused,
		textStyle = Type.title.copy(color = look.ink),
		keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go),
		onKeyboardAction = { model.unlock() },
		textObfuscationMode = TextObfuscationMode.Hidden,
		cursorBrush = SolidColor(look.brand),
		decorator = { inner ->
			Box(Modifier.heightIn(min = 56.dp).padding(horizontal = 20.dp), Alignment.CenterStart) {
				if (model.masterPassword.text.isEmpty()) Placeholder(label)
				inner()
			}
		},
	)
}

@Composable
private fun greeting(name: String): String {
	val first = name.substringBefore(' ')
	if (first.isEmpty()) return stringResource(R.string.unlock_locked)
	// It stays what it was when the page came: nobody wants a headline that changes on its own.
	val hour = remember { LocalTime.now().hour }
	return stringResource(
		when {
			hour in 5..10 -> R.string.unlock_greeting_morning
			hour >= 18 -> R.string.unlock_greeting_evening
			else -> R.string.unlock_greeting
		},
		first,
	)
}
