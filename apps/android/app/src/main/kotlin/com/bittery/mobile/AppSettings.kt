package com.bittery.mobile

import android.content.Context
import androidx.core.content.edit
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ItemSorting
import com.bittery.mobile.ui.items.SortingChoices
import com.bittery.mobile.ui.vaults.KeptIds
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** Which Account the app shows. It belongs to the app and not to Core, and it may point to one that is gone. */
interface ActiveAccount {
	val id: StateFlow<String?>

	fun choose(accountId: String)
}

/** Without a pointer to one that is here, the first one counts. */
fun List<AccountStatus>.active(id: String?) = find { it.accountId == id } ?: firstOrNull()

enum class Colors { Light, Dark, System }

/** What this phone remembers of how somebody wants the app. Nothing here is a secret. */
class AppSettings(context: Context) : ActiveAccount, SortingChoices, KeptIds {
	private val store = context.getSharedPreferences("app", Context.MODE_PRIVATE)
	private val chosenColors = MutableStateFlow(read<Colors>("colors") ?: Colors.System)

	override val id = MutableStateFlow(store.getString("activeAccount", null))

	override fun choose(accountId: String) {
		store.edit { putString("activeAccount", accountId) }
		id.value = accountId
	}

	val colors: StateFlow<Colors> = chosenColors

	fun choose(colors: Colors) {
		store.edit { putString("colors", colors.name) }
		chosenColors.value = colors
	}

	override fun get(isInVault: Boolean): ItemSorting? = read<ItemSorting>(sortingKey(isInVault))

	override fun set(isInVault: Boolean, sorting: ItemSorting) = store.edit { putString(sortingKey(isInVault), sorting.name) }

	private fun sortingKey(isInVault: Boolean) = if (isInVault) "sortingInVault" else "sorting"

	override fun read(name: String): Set<String> = store.getStringSet(name, null)?.toSet().orEmpty()

	override fun write(name: String, ids: Set<String>) = store.edit { putStringSet(name, ids) }

	private inline fun <reified T : Enum<T>> read(key: String): T? =
		enumValues<T>().find { it.name == store.getString(key, null) }
}
