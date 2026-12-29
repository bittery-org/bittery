package com.bittery.mobile.autofill

import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.protocol.LoginForPage
import com.bittery.mobile.core.protocol.LoginsForPage
import com.bittery.mobile.core.protocol.PageValue
import com.bittery.mobile.core.protocol.PasswordRecipe
import com.bittery.mobile.core.protocol.PhoneApp
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TypedLogin
import com.bittery.mobile.core.protocol.WhatToSave

private val STRONG = PasswordRecipe.Characters(digits = true, length = 20, symbols = true)

/** Asks Core on behalf of a website or an app. Which login belongs to whom is decided there. */
class LoginDesk(private val core: CoreClient) {
	suspend fun find(asking: Asking): LoginsForPage {
		val request =
			when (asking) {
				is Asking.Website -> RuntimeRequest.FindLogins(asking.address)
				is Asking.App -> RuntimeRequest.FindLoginsForApp(asking.app)
				is Asking.Page -> return LoginsForPage(logins = emptyList())
			}
		return (core.answer(request) as? RuntimeResponse.LoginsFound)?.logins ?: LoginsForPage(logins = emptyList())
	}

	/** `null` when Core refuses, for example because it is locked. [isForeign] says that a person has seen both and wants it. */
	suspend fun fill(asking: Asking, login: ChosenLogin, uses: Set<FieldUse>, isForeign: Boolean): Map<FieldUse, String>? {
		val wanted = uses.mapNotNull(VALUES::get)
		val request =
			when (asking) {
				is Asking.Website ->
					RuntimeRequest.FillIn(accountId = login.accountId, address = asking.address, isForeign = isForeign, itemId = login.itemId, place = null, wanted = wanted)
				is Asking.Page -> RuntimeRequest.FillInApp(accountId = login.accountId, app = asking.unknown, isForeign = isForeign, itemId = login.itemId, wanted = wanted)
				is Asking.App -> RuntimeRequest.FillInApp(accountId = login.accountId, app = asking.app, isForeign = isForeign, itemId = login.itemId, wanted = wanted)
			}
		val filled = core.answer(request) as? RuntimeResponse.FilledIn ?: return null
		return filled.values.associate { value -> uses.first { VALUES[it] == value.value } to value.text }
	}

	/** Core keeps it, in case the website takes it and nobody saves it. */
	suspend fun newPassword(accountId: String, asking: Asking): String? {
		val made = (core.answer(RuntimeRequest.MakePassword(STRONG)) as? RuntimeResponse.PasswordMade)?.made ?: return null
		val address = (asking as? Asking.Website)?.address
		core.answer(RuntimeRequest.NoteMadePassword(accountId = accountId, address = address, password = made.password, waitsFor = null)) ?: return null
		return made.password
	}

	/** [accountId] is where something new goes, if nothing else says it. */
	suspend fun whatToSave(typed: Typed, accountId: String?): WhatToSave {
		val request =
			when (val asking = typed.asking) {
				is Asking.Website -> RuntimeRequest.FindWhatToSave(accountId = accountId, page = asking.address, typed = TypedLogin(address = asking.address, password = typed.password, userName = typed.userName))
				// So it is always something new, and takes the place of nothing.
				is Asking.Page -> RuntimeRequest.FindWhatToSaveForApp(accountId = accountId, app = asking.unknown, password = typed.password, userName = typed.userName)
				is Asking.App -> RuntimeRequest.FindWhatToSaveForApp(accountId = accountId, app = asking.app, password = typed.password, userName = typed.userName)
			}
		return (core.answer(request) as? RuntimeResponse.WhatToSaveAnswer)?.answer ?: WhatToSave.Nothing
	}

	suspend fun remember(login: ChosenLogin, app: Asking.App) =
		core.answer(RuntimeRequest.RememberLoginApp(accountId = login.accountId, app = app.app, itemId = login.itemId, name = app.label)) != null

	private companion object {
		val VALUES = mapOf(FieldUse.UserName to PageValue.UserName, FieldUse.Password to PageValue.Password, FieldUse.Code to PageValue.OneTimeCode)
	}
}

/** Without a certificate Core finds nothing that belongs to it. */
private val Asking.Page.unknown
	get() = PhoneApp(certificates = emptyList(), packageName = packageName)

val LoginForPage.chosen
	get() = ChosenLogin(accountId, itemId)

/** Host and port of a saved address. Somebody has typed it, so it can be anything. */
fun placeOf(address: String) = address.substringAfter("://").substringBefore('/')

/** What it was saved for, where that is not the page itself. Somebody has to read it before they choose. */
val LoginForPage.savedFor
	get() = if (isExact) null else placeOf(address).ifEmpty { null }

/** What stands below the title, where there is only one line. It may be cut at the end, so the host comes first. */
val LoginForPage.note
	get() = listOfNotNull(savedFor, userName.ifEmpty { vaultName }).joinToString(" · ")
