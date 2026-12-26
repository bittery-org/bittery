package com.bittery.mobile

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import android.view.inputmethod.EditorInfo
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.ui.theme.BitteryTheme

/** A window of Bittery. As long as one is seen, Core knows that somebody is there. */
abstract class PrivateActivity : ComponentActivity() {
	protected val graph
		get() = (application as BitteryApp).graph

	override fun onCreate(savedInstanceState: Bundle?) {
		enableEdgeToEdge()
		super.onCreate(savedInstanceState)
		keepPrivate()
	}

	protected fun show(content: @Composable () -> Unit) = setContent {
		val colors by graph.settings.colors.collectAsStateWithLifecycle()
		val isDark = if (colors == Colors.System) isSystemInDarkTheme() else colors == Colors.Dark
		// The signs in the bars of the system have to be seen on the ground of the app.
		LaunchedEffect(isDark) {
			val none = Color.Transparent.toArgb()
			val bars = SystemBarStyle.auto(none, none) { isDark }
			enableEdgeToEdge(bars, bars)
		}
		BitteryTheme(isDark) { LearnsNothing(content) }
	}

	override fun onStart() {
		super.onStart()
		graph.presence.come()
	}

	override fun onResume() {
		super.onResume()
		graph.presence.awaitsAnswer = false
	}

	override fun onStop() {
		graph.presence.leave(isStaying = isChangingConfigurations)
		super.onStop()
	}

	/** Every page of Android that answers is opened here. `startActivity` comes along as well, with a number below 0. */
	@Suppress("OVERRIDE_DEPRECATION", "DEPRECATION")
	override fun startActivityForResult(intent: Intent, requestCode: Int, options: Bundle?) {
		super.startActivityForResult(intent, requestCode, options)
		if (requestCode >= 0) graph.presence.awaitsAnswer = true
	}

	/**
	 * Another app can open this window whenever it likes, also just before a finger comes down somewhere. So the
	 * first moment of it takes no touch.
	 */
	protected open val isOpenedByOthers = false
	private var seenAt = Long.MAX_VALUE

	override fun onWindowFocusChanged(hasFocus: Boolean) {
		super.onWindowFocusChanged(hasFocus)
		if (hasFocus && seenAt == Long.MAX_VALUE) seenAt = SystemClock.uptimeMillis()
	}

	override fun dispatchTouchEvent(event: MotionEvent) = isOpenedByOthers && event.downTime < seenAt.saturatingAdd(FIRST_MOMENT_MS) || super.dispatchTouchEvent(event)

	override fun onUserInteraction() {
		super.onUserInteraction()
		graph.presence.use()
	}

	/** It knows no window. The context of the app would look for the one in front. */
	private val nowhere by lazy { applicationContext.createConfigurationContext(resources.configuration) }

	/**
	 * Compose offers its fields to the password manager of the phone, whatever the window says. This one belongs
	 * to no window, so it never begins.
	 */
	override fun getSystemService(name: String): Any? = if (name == AUTOFILL) nowhere.getSystemService(name) else super.getSystemService(name)

	/** Nobody takes a picture of it, and nothing of another app lies above it. */
	private fun keepPrivate() {
		// Tests and developers need their pictures.
		if (!BuildConfig.DEBUG) window.setFlags(FLAG_SECURE, FLAG_SECURE)
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) window.setHideOverlayWindows(true)
		window.decorView.keepPrivate()
	}
}

/** For the root of each window, because a sheet has one of its own. */
fun View.keepPrivate() {
	// Android 11 cannot hide what other apps lay above it. A touch through that counts for nothing.
	filterTouchesWhenObscured = true
	// Nobody else has any business in these fields.
	importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
	importantForContentCapture = View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS
	if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)
}

/** As long as somebody needs to see that something else is there now. */
const val FIRST_MOMENT_MS = 500L

private fun Long.saturatingAdd(more: Long) = if (this > Long.MAX_VALUE - more) Long.MAX_VALUE else this + more

/** Android has a name for it, but hides it from apps. */
private const val AUTOFILL = "autofill"

/** A keyboard forgets what somebody writes here: the names of Items, addresses, notes. */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun LearnsNothing(content: @Composable () -> Unit) =
	InterceptPlatformTextInput(
		{ request, next ->
			next.startInputMethod { info ->
				request.createInputConnection(info).also { info.imeOptions = info.imeOptions or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING }
			}
		},
		content,
	)
