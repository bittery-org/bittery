package com.bittery.mobile

import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.ui.root.RootScreen
import com.bittery.mobile.ui.theme.BitteryTheme

class MainActivity : ComponentActivity() {
	private val graph
		get() = (application as BitteryApp).graph

	override fun onCreate(savedInstanceState: Bundle?) {
		enableEdgeToEdge()
		super.onCreate(savedInstanceState)
		keepPrivate()
		setContent {
			val colors by graph.settings.colors.collectAsStateWithLifecycle()
			val isDark = if (colors == Colors.System) isSystemInDarkTheme() else colors == Colors.Dark
			// The signs in the bars of the system have to be seen on the ground of the app.
			LaunchedEffect(isDark) {
				val none = Color.Transparent.toArgb()
				val bars = SystemBarStyle.auto(none, none) { isDark }
				enableEdgeToEdge(bars, bars)
			}
			BitteryTheme(isDark) { RootScreen(graph) }
		}
	}

	override fun onStart() {
		super.onStart()
		graph.biometricGate.showIn(this)
		graph.presence.come()
	}

	override fun onStop() {
		graph.presence.leave()
		super.onStop()
	}

	override fun onUserInteraction() {
		super.onUserInteraction()
		graph.presence.use()
	}

	/** Nobody takes a picture of it, and nothing of another app lies above it. */
	private fun keepPrivate() {
		// Tests and developers need their pictures.
		if (!BuildConfig.DEBUG) window.setFlags(FLAG_SECURE, FLAG_SECURE)
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) window.setHideOverlayWindows(true)
		// Another password manager has no business in these fields.
		window.decorView.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
			window.decorView.setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)
	}
}
