package com.bittery.mobile.passkeys

import android.util.Base64
import com.bittery.mobile.autofill.answer
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.NewPhonePasskey
import com.bittery.mobile.core.protocol.PasskeyCaller
import com.bittery.mobile.core.protocol.PasskeyChoice
import com.bittery.mobile.core.protocol.PasskeyPlace
import com.bittery.mobile.core.protocol.PhonePasskeyUse
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse

/** How a try with a passkey ended. */
sealed interface PasskeyOutcome {
	/** What the website gets. */
	class Done(val json: String) : PasskeyOutcome

	/** The website wants to be sure who holds the phone, and Core has seen no proof lately. */
	data object NeedsPerson : PasskeyOutcome

	data object Locked : PasskeyOutcome

	/** One of those that the website knows is here already. */
	data object Exists : PasskeyOutcome

	class Failed(val code: RuntimeErrorCode) : PasskeyOutcome
}

/** Asks Core on behalf of a website or an app. Core decides whether it may, and signs. */
class PasskeyDesk(private val core: CoreClient) {
	suspend fun find(caller: PasskeyCaller, wish: PasskeyWish): List<PasskeyChoice> =
		(core.answer(RuntimeRequest.FindPhonePasskeys(allowed = wish.allowed, caller = caller, rpId = wish.rpId)) as? RuntimeResponse.PasskeyChoices)?.choices.orEmpty()

	/** `null` when the website does not name the app that asks. */
	suspend fun places(caller: PasskeyCaller, wish: NewPasskeyWish): List<PasskeyChoice>? {
		val outcome = core.request(RuntimeRequest.FindPhonePasskeyPlaces(caller = caller, rpId = wish.rpId, userName = wish.userName))
		if (outcome is RuntimeOutcome.Failed && outcome.value.code == RuntimeErrorCode.AccessDenied) return null
		return ((outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.PasskeyChoices)?.choices.orEmpty()
	}

	suspend fun use(caller: PasskeyCaller, wish: PasskeyWish, hash: ByteArray?, chosen: PasskeyTask.Use): PasskeyOutcome {
		val passkey =
			PhonePasskeyUse(
				caller = caller,
				challenge = wish.challenge,
				clientDataHash = hash?.let(::base64Url),
				credentialId = chosen.credentialId,
				itemId = chosen.itemId,
				needsPerson = wish.needsPerson,
				rpId = wish.rpId,
			)
		return outcomeOf(RuntimeRequest.UsePhonePasskey(chosen.accountId, passkey))
	}

	suspend fun create(caller: PasskeyCaller, wish: NewPasskeyWish, hash: ByteArray?, place: PasskeyChoice): PasskeyOutcome {
		val itemId = place.itemId
		val passkey =
			NewPhonePasskey(
				caller = caller,
				challenge = wish.challenge,
				clientDataHash = hash?.let(::base64Url),
				excluded = wish.excluded,
				needsPerson = wish.needsPerson,
				place = if (itemId != null) PasskeyPlace.Login(itemId) else PasskeyPlace.NewLogin(place.vaultId),
				rpId = wish.rpId,
				rpName = wish.rpName,
				userDisplayName = wish.userDisplayName,
				userId = wish.userId,
				userName = wish.userName,
			)
		return outcomeOf(RuntimeRequest.CreatePhonePasskey(place.accountId, passkey))
	}

	private suspend fun outcomeOf(request: RuntimeRequest): PasskeyOutcome =
		when (val outcome = core.request(request)) {
			is RuntimeOutcome.Failed -> if (outcome.value.code == RuntimeErrorCode.AuthenticationRequired) PasskeyOutcome.Locked else PasskeyOutcome.Failed(outcome.value.code)
			is RuntimeOutcome.Succeeded ->
				when (val answer = outcome.value) {
					is RuntimeResponse.PasskeyUsed -> PasskeyOutcome.Done(answerOf(answer.assertion))
					is RuntimeResponse.PasskeyCreated -> PasskeyOutcome.Done(answerOf(answer.created))
					RuntimeResponse.PersonRequired -> PasskeyOutcome.NeedsPerson
					RuntimeResponse.PasskeyExists -> PasskeyOutcome.Exists
					else -> PasskeyOutcome.Failed(RuntimeErrorCode.InvariantViolation)
				}
		}
}

private fun base64Url(bytes: ByteArray) = Base64.encodeToString(bytes, Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP)
