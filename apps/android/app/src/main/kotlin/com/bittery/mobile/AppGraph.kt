package com.bittery.mobile

import android.content.Context
import com.bittery.mobile.autofill.Callers
import com.bittery.mobile.autofill.LoginDesk
import com.bittery.mobile.autofill.TypedLogins
import com.bittery.mobile.core.BiometricGate
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.openCore
import com.bittery.mobile.passkeys.PasskeyDesk
import com.bittery.mobile.platform.OpenedFiles
import com.bittery.mobile.platform.Pictures
import com.bittery.mobile.platform.Presence
import com.bittery.mobile.platform.SecretClipboard
import com.bittery.mobile.platform.inOwnLanguage
import com.bittery.mobile.ui.AppWords
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.items.Copying
import com.bittery.mobile.ui.items.ItemDeeds
import com.bittery.mobile.ui.vaults.VaultDeeds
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
	val callers = Callers(context)
	val logins = LoginDesk(core)
	val passkeys = PasskeyDesk(core)
	val typed = TypedLogins(scope)
	val openedFiles = OpenedFiles(context, core, scope)
	val messages = Messages()
	val words = AppWords { context.inOwnLanguage().resources }
	val otherAccounts = OtherAccounts(core, scope) { names -> messages.say(Message(words.get(R.string.accounts_still_locked, names))) }
	val deeds = ItemDeeds(core, scope, messages, words)
	val vaultDeeds = VaultDeeds(core, scope, messages, words, settings)
	val copying = Copying(core, SecretClipboard(context, scope), scope)
}
