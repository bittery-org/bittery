package com.bittery.mobile.ui.settings

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.view.autofill.AutofillManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

private const val CHROME = "com.android.chrome"

/** Whether Bittery fills in elsewhere. Android decides that, so this only shows it and leads there. */
@Composable
fun FillingSettings() {
	val context = LocalContext.current
	// The window of the app is hidden from the service, so its own context is asked.
	val autofill = remember(context) { context.applicationContext.getSystemService(AutofillManager::class.java) }
	if (autofill?.isAutofillSupported != true) return
	var isOn by remember { mutableStateOf(autofill.hasEnabledAutofillServices()) }
	LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { isOn = autofill.hasEnabledAutofillServices() }
	Column(Modifier.padding(top = 12.dp).fillMaxWidth().surface(Shapes.box, look.paper, look.shadowPaper)) {
		Row(
			Modifier.fillMaxWidth()
				.toggleable(isOn, role = Role.Switch) { context.openFillSettings() }
				.heightIn(min = 56.dp)
				.padding(horizontal = Sizes.spacingInset, vertical = 12.dp),
			Arrangement.spacedBy(12.dp),
			Alignment.CenterVertically,
		) {
			Column(Modifier.weight(1f)) {
				Text(stringResource(R.string.mobile_fill_setting), style = Type.row.medium)
				Text(stringResource(R.string.mobile_fill_setting_text), color = look.inkSoft, style = Type.small)
			}
			Switch(isOn)
		}
		if (isOn && context.packageManager.getLaunchIntentForPackage(CHROME) != null)
			Column(Modifier.padding(start = Sizes.spacingInset, end = Sizes.spacingInset, bottom = 14.dp), Arrangement.spacedBy(8.dp)) {
				Text(stringResource(R.string.mobile_fill_chrome), color = look.inkSoft, style = Type.small)
				Button(stringResource(R.string.mobile_fill_chrome_open), { context.openChromeSettings() })
			}
	}
}

private fun Context.openFillSettings() {
	val own = Uri.fromParts("package", packageName, null)
	// From Android 15 it leads to the page that decides about passwords and passkeys together.
	val pages =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) listOf(Settings.ACTION_CREDENTIAL_PROVIDER, Settings.ACTION_REQUEST_SET_AUTOFILL_SERVICE)
		else listOf(Settings.ACTION_REQUEST_SET_AUTOFILL_SERVICE)
	for (page in pages) if (open(Intent(page, own))) return
}

/** The page where Chrome lets another service fill in. An older one has no way there from outside. */
private fun Context.openChromeSettings() {
	val page =
		Intent(Intent.ACTION_APPLICATION_PREFERENCES)
			.setPackage(CHROME)
			.addCategory(Intent.CATEGORY_DEFAULT)
			.addCategory(Intent.CATEGORY_APP_BROWSER)
			.addCategory(Intent.CATEGORY_PREFERENCE)
	if (!open(page)) packageManager.getLaunchIntentForPackage(CHROME)?.let(::open)
}

private fun Context.open(intent: Intent) =
	try {
		startActivity(intent)
		true
	} catch (_: ActivityNotFoundException) {
		false
	}
