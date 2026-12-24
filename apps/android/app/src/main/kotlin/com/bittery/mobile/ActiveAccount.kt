package com.bittery.mobile

import android.content.Context
import androidx.core.content.edit
import com.bittery.mobile.core.protocol.AccountStatus

/** Which Account the app shows. It belongs to the app and not to Core, and it may point to one that is gone. */
interface ActiveAccount {
	var id: String?
}

class StoredActiveAccount(context: Context) : ActiveAccount {
	private val store = context.getSharedPreferences("app", Context.MODE_PRIVATE)

	override var id: String?
		get() = store.getString("activeAccount", null)
		set(value) = store.edit { putString("activeAccount", value) }
}

/** Without a pointer to one that is here, the first one counts. */
fun List<AccountStatus>.active(id: String?) = find { it.accountId == id } ?: firstOrNull()
