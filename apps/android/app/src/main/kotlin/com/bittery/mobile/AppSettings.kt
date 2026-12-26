package com.bittery.mobile

import android.content.Context
import androidx.core.content.edit
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ItemSorting
import com.bittery.mobile.ui.items.SortingChoices
import com.bittery.mobile.ui.vaults.KeptNotes
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** Which Account the app shows. It belongs to the app and not to Core, and it may point to one that is gone. */
interface ActiveAccount {
	val id: StateFlow<String?>

	fun choose(accountId: String)

	/** Nothing is left here of an Account that has left this phone. */
	fun keepOnly(accountIds: Set<String>)
}

/** Without a pointer to one that is here, the first one counts that nobody has to sign in to. */
fun List<AccountStatus>.active(id: String?) = find { it.accountId == id } ?: find { it.access != AccountAccessState.SignedOut } ?: firstOrNull()

enum class Colors { Light, Dark, System }

/** What this phone remembers of how somebody wants the app. Nothing here is a secret. */
class AppSettings(context: Context) : ActiveAccount, SortingChoices, KeptNotes {
	private val store = context.getSharedPreferences("app", Context.MODE_PRIVATE)
	private val notes = context.getSharedPreferences("notes", Context.MODE_PRIVATE)
	private var seen = emptySet<String>()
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

	override fun read(accountId: String): Set<String> = notes.getStringSet(accountId, null)?.toSet().orEmpty()

	override fun write(accountId: String, notes: Set<String>) = this.notes.edit { putStringSet(accountId, notes) }

	fun forgetNotes() = notes.edit { clear() }

	override fun keepOnly(accountIds: Set<String>) {
		val gone = notes.all.keys - accountIds
		if (gone.isNotEmpty()) notes.edit { gone.forEach(::remove) }
		// One that has just signed in may be chosen before Core names it.
		if (id.value in seen && id.value !in accountIds) {
			store.edit { remove("activeAccount") }
			id.value = null
		}
		seen = accountIds
	}

	private inline fun <reified T : Enum<T>> read(key: String): T? =
		enumValues<T>().find { it.name == store.getString(key, null) }
}
