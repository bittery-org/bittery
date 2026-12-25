package com.bittery.mobile.ui.filling

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.autofill.Asking
import com.bittery.mobile.autofill.ChosenLogin
import com.bittery.mobile.autofill.LoginDesk
import com.bittery.mobile.autofill.Typed
import com.bittery.mobile.autofill.answer
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.EditableItemDraft
import com.bittery.mobile.core.protocol.EditableLoginItemData
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.LoginForPage
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.WhatToSave
import kotlinx.coroutines.launch

/** What is new about a login that somebody typed somewhere else. Core says it, and the person decides. */
class SaveViewModel(
	private val core: CoreClient,
	private val desk: LoginDesk,
	private val typed: Typed,
	accountId: String,
	private val onDone: (isSaved: Boolean) -> Unit,
) : ViewModel() {
	val title = TextFieldState(typed.asking.name.removePrefix("www."))
	val userName = typed.userName

	/** Only for a page at home, whose port Android does not say. Somebody sees it and can add the port. */
	var address by mutableStateOf<TextFieldState?>(null)
		private set
	val asking = typed.asking

	/** `null` until Core has answered. */
	var what by mutableStateOf<WhatToSave?>(null)
		private set
	var places by mutableStateOf<ItemPlacesProjection?>(null)
		private set
	var vaultId by mutableStateOf<String?>(null)
	var changed by mutableStateOf<LoginForPage?>(null)

	/** "Next time too", for an app that no website names. */
	var isRemembered by mutableStateOf(false)
	var isWorking by mutableStateOf(false)
		private set
	var hasFailed by mutableStateOf(false)
		private set

	init {
		viewModelScope.launch {
			val website = asking as? Asking.Website
			if (website != null && desk.find(website).isPortOpen) address = TextFieldState(website.address)
			val answer = desk.whatToSave(typed, accountId)
			when (answer) {
				is WhatToSave.New -> vaultId = answer.vaultId
				is WhatToSave.Changed -> changed = answer.logins.singleOrNull()
				else -> return@launch onDone(false)
			}
			what = answer
			if (answer is WhatToSave.New)
				core.observeOpen(ObservationRequest.ItemPlaces(answer.accountId)).collect { places = (it as RuntimeProjection.ItemPlaces?)?.value }
		}
	}

	fun save() {
		if (isWorking) return
		isWorking = true
		hasFailed = false
		viewModelScope.launch {
			try {
				if (send()) onDone(true) else hasFailed = true
			} finally {
				isWorking = false
			}
		}
	}

	private suspend fun send(): Boolean {
		val new = what as? WhatToSave.New
		if (new == null) {
			val login = changed ?: return false
			return core.answer(RuntimeRequest.SetLoginPassword(login.accountId, login.itemId, typed.password)) is RuntimeResponse.Accepted
		}
		val data =
			EditableLoginItemData(
				password = typed.password,
				title = title.text.trim().toString().ifEmpty { asking.name },
				url = (address?.text?.trim()?.toString() ?: (asking as? Asking.Website)?.address)?.ifEmpty { null },
				username = userName.ifEmpty { null },
			)
		val made = core.answer(RuntimeRequest.CreateItem(new.accountId, EditableItemDraft.Login(data), vaultId ?: return false)) as? RuntimeResponse.Accepted
		val itemId = made?.itemId ?: return false
		if (isRemembered && asking is Asking.App) desk.remember(ChosenLogin(new.accountId, itemId), asking)
		return true
	}
}
