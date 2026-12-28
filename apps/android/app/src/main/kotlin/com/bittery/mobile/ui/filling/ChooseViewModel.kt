package com.bittery.mobile.ui.filling

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.autofill.Asking
import com.bittery.mobile.autofill.ChosenLogin
import com.bittery.mobile.autofill.FieldUse
import com.bittery.mobile.autofill.LoginDesk
import com.bittery.mobile.autofill.chosen
import com.bittery.mobile.autofill.savedFor
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.LoginForPage
import com.bittery.mobile.core.protocol.LoginsForPage
import kotlinx.coroutines.launch

/** A Login that somebody has touched. */
class Picked(val login: ChosenLogin, val title: String, val website: String?, val isForeign: Boolean)

/** Somebody picks a Login by hand. One that does not belong to who asks is filled in only after they have seen both. */
class ChooseViewModel(
	private val desk: LoginDesk,
	val asking: Asking,
	private val uses: Set<FieldUse>,
	private val onFill: (Map<FieldUse, String>) -> Unit,
) : ViewModel() {
	private var found by mutableStateOf<LoginsForPage?>(null)

	/** The Logins that belong here, of every open Account. `null` until Core has answered. */
	val fitting
		get() = found?.logins

	/**
	 * Logins of the same machine at home. Android does not say at which port the page is, so somebody has to say which
	 * service it is.
	 */
	val sameHost
		get() = found?.sameHost.orEmpty()
	val isPortOpen
		get() = found?.isPortOpen == true

	/** For a Login that somebody finds in the list. It is filled in at once, so its row says it as well. */
	fun savedFor(accountId: String, item: ListedItem) = fitting.orEmpty().find { it.chosen == ChosenLogin(accountId, item.itemId) }?.savedFor

	/** The page only looks like one that a Login belongs to. */
	val isSuspicious
		get() = found?.similar?.isSuspicious == true

	/** What somebody has to decide about, because it does not belong here or can be read on the way. */
	var picked by mutableStateOf<Picked?>(null)
		private set

	/** "Next time too". It is a yes of its own. */
	var isRemembered by mutableStateOf(false)
	var isWorking by mutableStateOf(false)
		private set
	var hasFailed by mutableStateOf(false)
		private set

	/** Whoever listens on the way could read it. */
	val isReadable = asking is Asking.Website && asking.address.startsWith("http://")

	init {
		viewModelScope.launch { found = desk.find(asking) }
	}

	fun pick(login: LoginForPage) = pick(Picked(login.chosen, login.title, login.address.ifEmpty { null }, isForeign = login !in fitting.orEmpty()))

	fun pick(accountId: String, item: ListedItem) {
		val login = ChosenLogin(accountId, item.itemId)
		pick(Picked(login, item.title, item.website, isForeign = fitting.orEmpty().none { it.chosen == login }))
	}

	private fun pick(login: Picked) {
		if (isWorking) return
		hasFailed = false
		isRemembered = false
		if (login.isForeign || isReadable) picked = login else fill(login)
	}

	fun drop() {
		if (!isWorking) picked = null
	}

	fun fill(login: Picked) {
		if (isWorking) return
		isWorking = true
		hasFailed = false
		viewModelScope.launch {
			try {
				val values = desk.fill(asking, login.login, uses, login.isForeign)
				if (values == null) hasFailed = true
				else {
					if (isRemembered && asking is Asking.App) desk.remember(login.login, asking)
					onFill(values)
				}
			} finally {
				isWorking = false
			}
		}
	}
}
