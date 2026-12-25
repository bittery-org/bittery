package com.bittery.mobile.ui.account

import androidx.annotation.StringRes
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CredentialChange
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.sharing.EMAIL
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

private const val LONGEST_NAME = 100
const val CODE_LENGTH = 6

enum class PersonLine { Name, Email, Password, Code }

class PersonViewModel(private val account: AccountViewModel, private val name: String, private val email: String) : ViewModel() {
	val newName = TextFieldState(name)
	val newEmail = TextFieldState(email)
	val masterPassword = TextFieldState()
	val code = TextFieldState()

	/** A code is on its way to the new address. */
	var isCodeSent by mutableStateOf(false)

	/** Without mail nobody proves the new address, so the person looks at it once more. */
	var isAsking by mutableStateOf(false)
	var isSaving by mutableStateOf(false)
		private set
	var problem by mutableStateOf<Pair<PersonLine, Int>?>(null)
		private set

	val address get() = newEmail.text.trim().toString().lowercase()
	val hasNewEmail get() = address != email.lowercase()

	init {
		viewModelScope.launch { snapshotFlow { listOf(newName, newEmail, masterPassword, code).map { it.text.toString() } }.drop(1).collect { problem = null } }
	}

	fun problemOf(line: PersonLine) = problem?.takeIf { it.first == line }?.second

	private fun fail(line: PersonLine, @StringRes text: Int): SavedPerson? {
		problem = line to text
		return null
	}

	/** What comes next. Nothing while there is something to correct or to answer. */
	enum class SavedPerson { Done, WithNewKit }

	suspend fun save(): SavedPerson? = whileSaving {
		val written = newName.text.trim().toString()
		val password = masterPassword.text.toString()
		if (isCodeSent) return@whileSaving changeEmail(code.text.toString())
		if (written.isEmpty()) return@whileSaving fail(PersonLine.Name, R.string.sign_up_name_title)
		if (hasNewEmail && !EMAIL.matches(address)) return@whileSaving fail(PersonLine.Email, R.string.sign_in_email_invalid)
		if (hasNewEmail && password.isEmpty()) return@whileSaving fail(PersonLine.Password, R.string.master_password_missing)
		if (written != name) account.changeName(written)?.let { return@whileSaving fail(PersonLine.Name, it.text) }
		if (!hasNewEmail) {
			account.say(R.string.saved)
			return@whileSaving SavedPerson.Done
		}
		when (val step = account.prepareEmail(password, address)) {
			is AccountViewModel.EmailStep.Problem -> fail(if (step.isAboutPassword) PersonLine.Password else PersonLine.Email, step.text)
			is AccountViewModel.EmailStep.Ready -> {
				if (step.needsCode) isCodeSent = true else isAsking = true
				null
			}
		}
	}

	/** After somebody has said that the address is right. */
	suspend fun confirm(): SavedPerson? {
		isAsking = false
		return whileSaving { changeEmail(null) }
	}

	private suspend fun changeEmail(code: String?): SavedPerson? {
		val line = if (code == null) PersonLine.Email else PersonLine.Code
		val password = masterPassword.text.toString()
		return when (val outcome = account.change(password, CredentialChange.Email(code = code, newEmail = address), if (code == null) R.string.email_refused else R.string.recover_code_wrong)) {
			Changed.Unknown -> fail(line, R.string.email_unknown)
			Changed.WrongPassword -> fail(PersonLine.Password, R.string.error_master_password_wrong).also { isCodeSent = false }
			is Changed.Refused -> fail(line, outcome.why)
			Changed.Locked -> null
			Changed.Done -> {
				account.prepareNextSheet(password)
				SavedPerson.WithNewKit
			}
		}
	}

	private suspend fun whileSaving(work: suspend () -> SavedPerson?): SavedPerson? {
		if (isSaving) return null
		isSaving = true
		try {
			return work()
		} finally {
			isSaving = false
		}
	}

	override fun onCleared() {
		masterPassword.clearText()
		code.clearText()
	}
}

/** What somebody is called, and how they sign in. */
@Composable
fun PersonPage(model: PersonViewModel, isTravelling: Boolean, onBack: () -> Unit, onNewKit: () -> Unit) {
	val scope = rememberCoroutineScope()
	fun next(step: suspend () -> PersonViewModel.SavedPerson?) {
		scope.launch {
			when (step()) {
				PersonViewModel.SavedPerson.Done -> onBack()
				PersonViewModel.SavedPerson.WithNewKit -> onNewKit()
				null -> Unit
			}
		}
	}
	val busy = if (model.isSaving) stringResource(R.string.saving) else null
	if (model.isCodeSent)
		return SettingPage(stringResource(R.string.email_change), { model.isCodeSent = false }, stringResource(R.string.email_change), { next(model::save) }, busy, isEnabled = model.code.text.length == CODE_LENGTH) {
			SettingText(stringResource(R.string.recover_code_text, model.address), stringResource(R.string.recover_code_title) + ".")
			CodeField(model.code, error(model, PersonLine.Code)) { next(model::save) }
		}
	SettingPage(stringResource(R.string.setting_edit), onBack, stringResource(R.string.save), { next(model::save) }, busy) {
		Field(
			model.newName,
			stringResource(R.string.sign_up_name),
			error = error(model, PersonLine.Name),
			keyboard = KeyboardOptions(KeyboardCapitalization.Words, imeAction = ImeAction.Next),
			transformation = InputTransformation.maxLengthTrim(LONGEST_NAME),
		)
		Field(
			model.newEmail,
			stringResource(R.string.sign_in_email),
			hint = stringResource(if (isTravelling) R.string.travel_first_email else R.string.sign_up_email_hint),
			error = error(model, PersonLine.Email),
			isEnabled = !isTravelling,
			keyboard = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Email, imeAction = ImeAction.Done),
		)
		if (model.hasNewEmail) {
			MasterPasswordField(model.masterPassword, error(model, PersonLine.Password)) { next(model::save) }
			SettingText(stringResource(R.string.setting_kit_ends))
		}
	}
	if (model.isAsking)
		Question(
			stringResource(R.string.email_question, model.address),
			stringResource(R.string.email_change),
			onConfirm = { next(model::confirm) },
			onLeave = { model.isAsking = false },
			cancel = stringResource(R.string.cancel),
			text = stringResource(R.string.email_question_text),
		)
}

@Composable
private fun error(model: PersonViewModel, line: PersonLine) =
	model.problemOf(line)?.let { if (it == R.string.email_unknown) stringResource(it, model.address) else stringResource(it) }

/** Six digits from a mail. */
@Composable
fun CodeField(code: TextFieldState, error: String?, hint: String? = null, onDone: () -> Unit) =
	Field(
		code,
		stringResource(R.string.recover_code),
		hint = hint,
		error = error,
		keyboard = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Go),
		writing = Type.secret,
		transformation = InputTransformation {
			val digits = asCharSequence().filter(Char::isDigit).take(CODE_LENGTH).toString()
			if (digits != asCharSequence().toString()) replace(0, length, digits)
		},
		onDone = { onDone() },
	)
