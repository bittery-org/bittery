package com.bittery.mobile.platform

import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import com.bittery.mobile.core.protocol.WordLanguage

/** The language that the texts of the app are in. */
val Resources.language get() = if (configuration.locales[0].language == "de") WordLanguage.De else WordLanguage.En

/**
 * The texts in the language that somebody has chosen for Bittery. A service does not always get it from Android,
 * only a window does.
 */
fun Context.inOwnLanguage(): Context {
	if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return this
	val chosen = getSystemService(LocaleManager::class.java).applicationLocales
	if (chosen.isEmpty) return this
	return createConfigurationContext(Configuration(resources.configuration).apply { setLocales(chosen) })
}
