package com.bittery.mobile.platform

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings

/** Where somebody allows what they have refused before. Android does not ask a third time. */
fun Context.openAppSettings() =
	startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
