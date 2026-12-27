package com.bittery.mobile.ui.settings

import android.app.LocaleManager
import android.content.Intent
import android.os.Build
import android.os.LocaleList
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.BuildConfig
import com.bittery.mobile.Colors
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.ui.account.AccessSettings
import com.bittery.mobile.ui.account.AccountViewModel
import com.bittery.mobile.ui.account.DataSettings
import com.bittery.mobile.ui.account.PersonHead
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Segmented
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.items.GroupWord
import com.bittery.mobile.ui.items.aboveDock
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.root.AccountSetting
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import kotlin.time.Duration
import kotlin.time.Duration.Companion.days
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes

/** As Core spells it. */
private val NEVER = (-1).milliseconds
private val ON_LEAVING = Duration.ZERO
private val LOCK_TIMES = listOf(5.minutes, 10.minutes, 30.minutes, 1.hours, NEVER)
private val REENTRY_TIMES = listOf(14.days, 30.days, 60.days, 90.days)

/** What is set on this phone. What concerns the Account everywhere comes above it. */
@Composable
fun SettingsScreen(model: SettingsViewModel, account: AccountViewModel, me: AccountDisplayIdentity?, loadsIcons: Boolean, isTravelling: Boolean, colors: Colors, onColors: (Colors) -> Unit, onOpen: (AccountSetting) -> Unit) {
	val settings by model.settings.collectAsStateWithLifecycle()
	LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
		model.look()
		account.load()
	}
	val messages = LocalMessages.current
	val words = LocalResources.current
	LaunchedEffect(settings.problem) {
		val problem = settings.problem ?: return@LaunchedEffect
		messages.say(Message(words.getString(problem.text), isProblem = true))
		model.forgetProblem()
	}
	Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(aboveDock)) {
		if (me != null) PersonHead(me) { onOpen(AccountSetting.Person) }
		AccessSettings(account, onOpen)
		GroupWord(stringResource(R.string.settings_this_device))
		Column(Modifier.fillMaxWidth().surface(Shapes.box, look.paper, look.shadowPaper)) {
			Line(stringResource(R.string.colors)) {
				Segmented(
					listOf(
						Colors.Light to stringResource(R.string.colors_light),
						Colors.Dark to stringResource(R.string.colors_dark),
						Colors.System to stringResource(R.string.colors_system),
					),
					colors,
					onColors,
				)
			}
			LanguageLine()
			Between()
			LockLine(settings.lockAfter, model::lockAfter)
			settings.fingerprint?.let { fingerprint ->
				Between()
				FingerprintLine(fingerprint, model::useFingerprint)
				if (fingerprint == Fingerprint.On) {
					Between()
					Line(stringResource(R.string.reentry_after)) {
						Segmented(
							REENTRY_TIMES.map { it to stringResource(R.string.reentry_days, it.inWholeDays) },
							settings.reentryAfter,
							model::reentryAfter,
						)
					}
				}
			}
			Between()
			SwitchLine(stringResource(R.string.website_icons), loadsIcons, model::loadIcons)
			settings.routes?.let { routes ->
				Between()
				Line(stringResource(R.string.private_routes)) { ServerRoutes(model, routes, settings) }
			}
		}
		FillingSettings()
		DataSettings(isTravelling, onOpen)
		Text(
			"Bittery ${BuildConfig.VERSION_NAME}  ·  ${stringResource(R.string.about_license)}",
			Modifier.padding(horizontal = Sizes.spacingInset, vertical = 16.dp),
			color = look.inkQuiet,
			style = Type.small,
		)
	}
}

/** From Android 13 an app can have another language than the phone. */
@Composable
private fun LanguageLine() {
	if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
	val context = LocalContext.current
	Between()
	Line(stringResource(R.string.language)) {
		Segmented(listOf("de" to "Deutsch", "en" to "English"), if (LocalResources.current.configuration.locales[0].language == "de") "de" else "en", {
			context.getSystemService(LocaleManager::class.java).applicationLocales = LocaleList.forLanguageTags(it)
		})
	}
}

@Composable
private fun LockLine(lockAfter: Duration?, onChoose: (Duration) -> Unit) {
	Line(stringResource(R.string.lock_by_itself)) {
		// Too long to stand beside the times.
		Segmented(listOf(ON_LEAVING to stringResource(R.string.mobile_lock_on_leaving)), lockAfter, onChoose)
		// Whatever was chosen before stands among the others.
		val times = if (lockAfter == null || lockAfter == ON_LEAVING || lockAfter in LOCK_TIMES) LOCK_TIMES else (LOCK_TIMES - NEVER + lockAfter).sorted() + NEVER
		Segmented(
			times.map {
				it to
					when {
						it == NEVER -> stringResource(R.string.lock_never)
						it < 1.hours -> stringResource(R.string.lock_minutes, it.inWholeMinutes)
						else -> stringResource(R.string.lock_hours, it.inWholeHours)
					}
			},
			lockAfter,
			onChoose,
		)
	}
}

@Composable
private fun FingerprintLine(fingerprint: Fingerprint, onChange: (Boolean) -> Unit) {
	val name = stringResource(R.string.biometric_unlock, stringResource(R.string.biometric_fingerprint))
	if (fingerprint == Fingerprint.NotSetUp) {
		val activity = LocalActivity.current
		return Line(name) {
			Text(stringResource(R.string.mobile_fingerprint_not_set_up), color = look.inkQuiet, style = Type.small)
			Button(stringResource(R.string.mobile_open_settings), {
				activity?.startActivity(Intent(Settings.ACTION_BIOMETRIC_ENROLL))
			})
		}
	}
	SwitchLine(name, fingerprint == Fingerprint.On, onChange)
}

@Composable
private fun SwitchLine(name: String, isOn: Boolean, onChange: (Boolean) -> Unit) =
	Row(
		Modifier.fillMaxWidth()
			.toggleable(isOn, role = Role.Switch, onValueChange = onChange)
			.heightIn(min = 56.dp)
			.padding(horizontal = Sizes.spacingInset, vertical = 12.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Text(name, Modifier.weight(1f), style = Type.row.medium)
		Switch(isOn)
	}

@Composable
private fun Line(name: String, content: @Composable ColumnScope.() -> Unit) {
	Column(
		Modifier.fillMaxWidth().padding(start = Sizes.spacingInset, top = 12.dp, end = Sizes.spacingInset, bottom = 14.dp),
		Arrangement.spacedBy(8.dp),
	) {
		Text(name, style = Type.row.medium)
		content()
	}
}

@Composable
private fun Between() {
	Box(Modifier.padding(horizontal = Sizes.spacingInset).fillMaxWidth().height(1.dp).background(look.line))
}
