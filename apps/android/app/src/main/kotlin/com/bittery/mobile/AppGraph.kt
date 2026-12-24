package com.bittery.mobile

import android.content.Context
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.openCore

/** What lives as long as the process. ViewModels get it from here. */
class AppGraph(context: Context) {
	val core: CoreClient = openCore(context)
	val activeAccount = StoredActiveAccount(context)
}
