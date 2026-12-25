package com.bittery.mobile.platform

import android.content.res.Resources
import com.bittery.mobile.core.protocol.WordLanguage

/** The language that the texts of the app are in. */
val Resources.language get() = if (configuration.locales[0].language == "de") WordLanguage.De else WordLanguage.En
