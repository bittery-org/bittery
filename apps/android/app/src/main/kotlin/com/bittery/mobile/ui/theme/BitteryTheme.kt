package com.bittery.mobile.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf

private val LocalLook = staticCompositionLocalOf<Look> { error("Outside of BitteryTheme") }

/** The colours, shadows and grounds of the moment. */
val look: Look
	@Composable @ReadOnlyComposable get() = LocalLook.current

@Composable
fun BitteryTheme(isDark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
	val look = if (isDark) DarkLook else LightLook
	val scheme = if (isDark) darkColorScheme() else lightColorScheme()
	// Only for what Material draws by itself, such as the handle of a sheet.
	val colors =
		scheme.copy(
			primary = look.brand,
			surface = look.sheet,
			onSurface = look.ink,
			surfaceContainerLow = look.sheet,
			scrim = look.veil,
		)
	MaterialTheme(colorScheme = colors) {
		CompositionLocalProvider(
			LocalLook provides look,
			LocalContentColor provides look.ink,
			LocalTextStyle provides Type.row,
			LocalTextSelectionColors provides TextSelectionColors(look.brand, look.brand.copy(alpha = 0.35f)),
			content = content,
		)
	}
}
