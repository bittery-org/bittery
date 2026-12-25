package com.bittery.mobile.ui.account

import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountKeyKind
import com.bittery.mobile.core.protocol.CredentialChange
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.ui.text
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** How many signs somebody copies from the end of a sheet, to show that they have it. */
const val LAST_CHARACTERS = 5

/** Where somebody is with their Emergency Kit. */
sealed interface KitStep {
	/** What it is, and whether they still have it. */
	data object Overview : KitStep

	/** They look at their sheet once. */
	data class Check(val isNew: Boolean) : KitStep

	/** A new key needs the master password first. */
	data class Password(val kind: AccountKeyKind) : KitStep

	/** A sheet with a new Recovery Key. It counts once it is saved. */
	class Sheet(val sheet: NewSheet, val isSaved: Boolean = false) : KitStep

	/** A sheet with a new Secret Key. It counts once they have shown that they have it. */
	class SecretSheet(val sheet: NewSheet) : KitStep

	class SecretCheck(val sheet: NewSheet) : KitStep

	/** The change may have arrived. Sending it again finds out, and does no harm if it has. */
	class NoAnswer(@StringRes val text: Int, val again: KitStep) : KitStep
}

/** The keys live only here. Whoever leaves the page before the end forgets them, and the old ones go on. */
class KitViewModel(private val account: AccountViewModel, private val onDone: () -> Unit) : ViewModel() {
	val masterPassword = TextFieldState()
	val lastCharacters = TextFieldState()

	/** Whoever has just changed the password or the address comes here with the new sheet. */
	var step by mutableStateOf<KitStep>(account.takeSheet()?.let { KitStep.Sheet(it) } ?: KitStep.Overview)
		private set

	@get:StringRes
	var problem by mutableStateOf<Int?>(null)
		private set
	var isBusy by mutableStateOf(false)
		private set

	/** They have looked at the new Secret Key a moment ago, and nobody has to type the same signs twice. */
	private var checked: String? = null

	init {
		viewModelScope.launch { snapshotFlow { masterPassword.text.toString() to lastCharacters.text.toString() }.drop(1).collect { problem = null } }
	}

	fun goTo(next: KitStep) {
		problem = null
		masterPassword.clearText()
		lastCharacters.clearText()
		step = next
	}

	fun prepare(kind: AccountKeyKind) = work {
		val password = masterPassword.text.toString()
		if (password.isEmpty()) return@work fail(R.string.master_password_missing)
		val (sheet, code) = account.prepareSheet(password, kind)
		when {
			sheet == null -> fail(if (code == RuntimeErrorCode.CredentialsRejected) R.string.error_master_password_wrong else checkNotNull(code).text)
			kind == AccountKeyKind.SecretKey -> goTo(KitStep.SecretSheet(sheet))
			else -> goTo(KitStep.Sheet(sheet))
		}
	}

	/** First the file, then the change: so nobody is left with a key that they do not have. */
	fun noteSaved(now: KitStep) {
		if (now is KitStep.SecretSheet) goTo(KitStep.SecretCheck(now.sheet))
		else if (now is KitStep.Sheet) {
			step = KitStep.Sheet(now.sheet, isSaved = true)
			makeItCount()
		}
	}

	fun noteNotSaved() = account.say(R.string.kit_download_failed, isProblem = true)

	fun makeItCount() {
		val now = step
		val sheet = (now as? KitStep.Sheet ?: (now as? KitStep.NoAnswer)?.again as? KitStep.Sheet)?.sheet ?: return
		work {
			val saved = KitStep.Sheet(sheet, isSaved = true)
			when (val outcome = account.change(sheet.masterPassword, CredentialChange.RecoveryKey, R.string.kit_not_changed)) {
				Changed.Done -> {
					val typed = checked
					if (typed == null) return@work goTo(KitStep.Check(isNew = true))
					account.checkKit(typed)
					account.say(R.string.secret_key_done)
					onDone()
				}
				Changed.Unknown -> step = KitStep.NoAnswer(R.string.kit_unknown_text, saved)
				is Changed.Refused -> {
					step = saved
					fail(outcome.why)
				}
				Changed.WrongPassword -> {
					step = saved
					fail(R.string.kit_not_changed)
				}
				Changed.Locked -> Unit
			}
		}
	}

	/** Signs every other device out. */
	fun switchSecretKey() {
		val now = step
		val check = now as? KitStep.SecretCheck ?: (now as? KitStep.NoAnswer)?.again as? KitStep.SecretCheck ?: return
		val sheet = check.sheet
		work {
			val typed = lastCharacters.text.toString()
			if (typed.length != LAST_CHARACTERS || sheet.kit.secretKey?.endsWith(typed) != true) return@work fail(R.string.secret_key_check_wrong)
			when (val outcome = account.change(sheet.masterPassword, CredentialChange.SecretKey, R.string.secret_key_refused)) {
				Changed.Unknown -> step = KitStep.NoAnswer(R.string.secret_key_unknown_text, check)
				is Changed.Refused -> {
					step = check
					fail(outcome.why)
				}
				Changed.WrongPassword -> {
					step = check
					fail(R.string.error_master_password_wrong)
				}
				Changed.Locked -> Unit
				Changed.Done -> {
					checked = typed
					// Without the new sheet its page asks for the master password once more.
					val (next) = account.prepareSheet(sheet.masterPassword, AccountKeyKind.RecoveryKey)
					goTo(next?.let { KitStep.Sheet(it) } ?: KitStep.Password(AccountKeyKind.RecoveryKey))
				}
			}
		}
	}

	fun check() = work {
		val wrong = account.checkKit(lastCharacters.text.toString())
		if (wrong != null) return@work fail(wrong)
		account.say(R.string.kit_check_done)
		onDone()
	}

	private fun fail(@StringRes text: Int) {
		problem = text
	}

	private fun work(action: suspend () -> Unit) {
		if (isBusy) return
		isBusy = true
		problem = null
		viewModelScope.launch {
			try {
				action()
			} finally {
				isBusy = false
			}
		}
	}

	override fun onCleared() {
		masterPassword.clearText()
		lastCharacters.clearText()
		step = KitStep.Overview
	}
}
