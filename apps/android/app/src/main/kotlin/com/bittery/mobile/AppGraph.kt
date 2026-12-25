package com.bittery.mobile

import android.content.Context
import com.bittery.mobile.core.BiometricGate
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.openCore
import com.bittery.mobile.platform.OpenedFiles
import com.bittery.mobile.platform.Pictures
import com.bittery.mobile.platform.Presence
import com.bittery.mobile.platform.SecretClipboard
import com.bittery.mobile.ui.AppWords
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.items.Copying
import com.bittery.mobile.ui.items.ItemDeeds
import com.bittery.mobile.ui.vaults.VaultDeeds
import com.bittery.mobile.ui.vaults.VaultMemory
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/** What lives as long as the process. ViewModels get it from here. */
class AppGraph(context: Context) {
	val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
	val biometricGate = BiometricGate()
	val core: CoreClient = openCore(context, biometricGate)
	val settings = AppSettings(context)
	val presence = Presence(context, core, settings, scope)
	val pictures = Pictures(core, scope)
	val openedFiles = OpenedFiles(context, core, scope)
	val messages = Messages()
	val otherAccounts = OtherAccounts(core, scope) { names -> messages.say(Message(context.getString(R.string.accounts_still_locked, names))) }
	private val words = AppWords(context.resources)
	val deeds = ItemDeeds(core, scope, messages, words)
	val vaultDeeds = VaultDeeds(core, scope, messages, words, VaultMemory(settings))
	val copying = Copying(core, SecretClipboard(context, scope), scope)
}
