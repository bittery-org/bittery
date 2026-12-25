package com.bittery.mobile.ui.items.entry

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.MadePassword
import com.bittery.mobile.core.protocol.NewPassword
import com.bittery.mobile.core.protocol.NewPasswordStrength
import com.bittery.mobile.core.protocol.PasswordRecipe
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.WordLanguage
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.items.pageOf
import com.bittery.mobile.ui.text
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** Asks Core for a password, says how good the one in the field is, and keeps how the last one was made. */
class PasswordMaker(
	private val core: CoreClient,
	private val accountId: String,
	private val scope: CoroutineScope,
	private val password: TextFieldState,
	language: WordLanguage,
) {
	private var made by mutableStateOf<NewPassword?>(null)
	private var typedStrength by mutableStateOf<NewPasswordStrength?>(null)
	private var making: Job? = null

	var characters by mutableStateOf(PasswordRecipe.Characters(digits = true, length = 16, symbols = true))
		private set

	var words by mutableStateOf(PasswordRecipe.Words(count = 4, language))
		private set

	/** How the password in the field was made. Nothing for one that somebody typed. */
	val recipe get() = made?.takeIf { password.text.contentEquals(it.password) }?.recipe

	/** `null` until Core has answered. */
	val strength get() = if (recipe != null) made?.strength else typedStrength

	init {
		scope.launch {
			snapshotFlow { password.text.toString() }.collectLatest { typed ->
				typedStrength = null
				if (typed.isEmpty() || recipe != null) return@collectLatest
				val answer = core.request(RuntimeRequest.RatePassword(typed)) as? RuntimeOutcome.Succeeded
				typedStrength = (answer?.value as? RuntimeResponse.PasswordRated)?.strength
			}
		}
	}

	/** Whoever drags the slider asks faster than Core answers. Only the last answer counts. */
	fun make(next: PasswordRecipe = recipe ?: characters) {
		when (next) {
			is PasswordRecipe.Characters -> characters = next
			is PasswordRecipe.Words -> words = next
		}
		making?.cancel()
		making =
			scope.launch {
				val answer = core.request(RuntimeRequest.MakePassword(next)) as? RuntimeOutcome.Succeeded
				val new = (answer?.value as? RuntimeResponse.PasswordMade)?.made ?: return@launch
				made = new
				password.setTextAndPlaceCursorAtEnd(new.password)
			}
	}

	/** What Bittery made lately and somebody took along, the last one first. */
	var earlier by mutableStateOf<List<MadePassword>>(emptyList())
		private set

	fun lookBack() {
		scope.launch {
			val answer = core.request(RuntimeRequest.ReadMadePasswords(accountId)) as? RuntimeOutcome.Succeeded
			earlier = (answer?.value as? RuntimeResponse.MadePasswords)?.passwords.orEmpty()
		}
	}

	fun take(earlier: MadePassword) {
		making?.cancel()
		password.setTextAndPlaceCursorAtEnd(earlier.password)
	}

	/** One that somebody only tried is not kept. */
	suspend fun noteSaved(website: String) {
		if (recipe != null) core.request(RuntimeRequest.NoteMadePassword(accountId = accountId, address = website.ifEmpty { null }?.let(::pageOf), password = password.text.toString(), waitsFor = null))
	}

	fun forget() {
		making?.cancel()
		made = null
		password.clearText()
	}
}
