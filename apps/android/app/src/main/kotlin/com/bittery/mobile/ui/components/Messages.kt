package com.bittery.mobile.ui.components

import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import kotlinx.coroutines.delay

private const val SHOWN_MS = 5_000L

/** [action] is offered as long as the message is there. */
class Message(
	val text: String,
	val isProblem: Boolean = false,
	@StringRes val action: Int? = null,
	/** Until something else is said, for work that takes its time. */
	val stays: Boolean = false,
	/** The Accounts whose Items or Vaults it names. It is only there as long as all of them are open. */
	val about: Set<String> = emptySet(),
	val onAction: () -> Unit = {},
)

/** What the app has to say about something that somebody just did. One at a time, and the newest counts. */
class Messages {
	var shown by mutableStateOf<Message?>(null)
		private set

	/** The open Accounts, as long as somebody is behind the gate. */
	var open: Set<String> = emptySet()
		set(accounts) {
			field = accounts
			if (shown?.about?.all(accounts::contains) == false) shown = null
		}

	/** An answer may come after the Lock, and then it says nothing any more. */
	fun say(message: Message) {
		if (message.about.all(open::contains)) shown = message
	}

	fun forget() {
		shown = null
	}
}

val LocalMessages = staticCompositionLocalOf { Messages() }

@Composable
fun MessageLine(messages: Messages, modifier: Modifier = Modifier) {
	val message = messages.shown
	val accessibility = LocalAccessibilityManager.current
	LaunchedEffect(message) {
		if (message == null || message.stays) return@LaunchedEffect
		// Whoever needs more time to read or to press has said so in the settings of the phone.
		val time = accessibility?.calculateRecommendedTimeoutMillis(SHOWN_MS, containsText = true, containsControls = message.action != null)
		delay(time ?: SHOWN_MS)
		messages.forget()
	}
	AnimatedContent(
		message,
		modifier,
		transitionSpec = { (fadeIn() + slideInVertically { it / 2 }) togetherWith fadeOut() using SizeTransform(clip = false) },
		contentAlignment = Alignment.BottomCenter,
		label = "message",
	) { shown ->
		if (shown != null)
			Row(
				Modifier.padding(horizontal = 16.dp)
					.widthIn(max = 480.dp)
					.fillMaxWidth()
					.surface(Shapes.box, look.lift, look.shadowRaise)
					.heightIn(min = 52.dp)
					.padding(horizontal = 16.dp, vertical = 8.dp)
					.semantics { liveRegion = LiveRegionMode.Polite },
				Arrangement.spacedBy(10.dp),
				Alignment.CenterVertically,
			) {
				if (shown.isProblem) Sign(R.drawable.lucide_circle_alert, tint = look.dangerInk)
				Text(shown.text, Modifier.weight(1f))
				if (shown.action != null)
					Button(
						stringResource(shown.action),
						{
							shown.onAction()
							messages.forget()
						},
					)
			}
	}
}
