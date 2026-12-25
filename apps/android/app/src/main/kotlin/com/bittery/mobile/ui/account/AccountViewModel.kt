package com.bittery.mobile.ui.account

import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountKeyKind
import com.bittery.mobile.core.protocol.CredentialChange
import com.bittery.mobile.core.protocol.CurrentUserData
import com.bittery.mobile.core.protocol.DeviceSession
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.kit.codeOf
import com.bittery.mobile.ui.text
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** After these new credentials may count, or not. Core may have sent the request before. */
val MAYBE_APPLIED = setOf(RuntimeErrorCode.OutcomeUnknown, RuntimeErrorCode.RuntimeClosed, RuntimeErrorCode.Cancelled, RuntimeErrorCode.InvariantViolation)

/** What became of new credentials. */
sealed interface Changed {
	data object Done : Changed

	/** They count, but this phone could not open the Account with them, and the lock page comes. */
	data object Locked : Changed

	/** No answer came. The same change can be sent again to find out. */
	data object Unknown : Changed

	data object WrongPassword : Changed

	class Refused(@StringRes val why: Int) : Changed
}

/** A sheet that is not saved yet, and the password that makes it count. Both live only as long as the pages. */
class NewSheet(val kit: EmergencyKit, val masterPassword: String)

/** What concerns the Account everywhere: how somebody gets in, and where they are. Only the Server knows it. */
class AccountViewModel(private val core: CoreClient, val accountId: String, private val messages: Messages, private val words: Words) : ViewModel() {
	var user by mutableStateOf<CurrentUserData?>(null)
		private set

	/** This phone first, then what was used last. Nothing until the Server has said it. */
	var devices by mutableStateOf<List<DeviceSession>?>(null)
		private set
	var areDevicesUnknown by mutableStateOf(false)
		private set

	/** The next page of the kit begins with it. */
	private var nextSheet: NewSheet? = null

	fun takeSheet() = nextSheet.also { nextSheet = null }

	fun load() {
		viewModelScope.launch { loadUser() }
		viewModelScope.launch { loadDevices() }
	}

	private suspend fun loadUser() {
		val answer = core.request(RuntimeRequest.ReadCurrentUser(accountId)) as? RuntimeOutcome.Succeeded
		(answer?.value as? RuntimeResponse.CurrentUser)?.let { user = it.user }
	}

	private suspend fun loadDevices() {
		val answer = core.request(RuntimeRequest.ReadDeviceSessions(accountId)) as? RuntimeOutcome.Succeeded
		val sessions = (answer?.value as? RuntimeResponse.DeviceSessions)?.sessions
		areDevicesUnknown = sessions == null
		if (sessions != null) devices = sessions.sortedByDescending { it.lastActiveAt }.sortedByDescending { it.isCurrentSession }
	}

	/** [refused] is what is said for a reason that has no code. */
	suspend fun change(masterPassword: String, change: CredentialChange, @StringRes refused: Int): Changed {
		val outcome = core.request(RuntimeRequest.ChangeCredentials(accountId = accountId, change = change, currentMasterPassword = masterPassword))
		if (outcome is RuntimeOutcome.Succeeded) {
			load()
			if ((outcome.value as? RuntimeResponse.CredentialsChanged)?.unlocked == false) return Changed.Locked
			return Changed.Done
		}
		return when (val code = (outcome as RuntimeOutcome.Failed).value.code) {
			in MAYBE_APPLIED -> Changed.Unknown
			RuntimeErrorCode.CredentialsRejected -> Changed.WrongPassword
			RuntimeErrorCode.AuthenticationUnavailable -> Changed.Refused(refused)
			else -> Changed.Refused(code.text)
		}
	}

	/** Whether the new email address needs a code from a mail. */
	sealed interface EmailStep {
		class Ready(val needsCode: Boolean) : EmailStep

		class Problem(val isAboutPassword: Boolean, @StringRes val text: Int) : EmailStep
	}

	suspend fun prepareEmail(masterPassword: String, email: String): EmailStep =
		when (val outcome = core.request(RuntimeRequest.PrepareEmailChange(accountId = accountId, currentMasterPassword = masterPassword, newEmail = email))) {
			is RuntimeOutcome.Succeeded -> EmailStep.Ready((outcome.value as RuntimeResponse.EmailChangePrepared).codeRequired)
			is RuntimeOutcome.Failed ->
				when (val code = outcome.value.code) {
					RuntimeErrorCode.CredentialsRejected -> EmailStep.Problem(isAboutPassword = true, code.text)
					RuntimeErrorCode.AuthenticationUnavailable -> EmailStep.Problem(isAboutPassword = false, R.string.email_refused)
					else -> EmailStep.Problem(isAboutPassword = false, code.text)
				}
		}

	/** A new key does not count before the change of its kind. */
	suspend fun prepareSheet(masterPassword: String, kind: AccountKeyKind): Pair<NewSheet?, RuntimeErrorCode?> =
		when (val outcome = core.request(RuntimeRequest.PrepareAccountKey(accountId = accountId, currentMasterPassword = masterPassword, kind = kind))) {
			is RuntimeOutcome.Succeeded -> NewSheet((outcome.value as RuntimeResponse.AccountKeyPrepared).kit, masterPassword) to null
			is RuntimeOutcome.Failed -> null to outcome.value.code
		}

	/** After a change that has ended the Recovery Key. Without a sheet the settings say that the kit is missing. */
	suspend fun prepareNextSheet(masterPassword: String): Boolean {
		nextSheet = prepareSheet(masterPassword, AccountKeyKind.RecoveryKey).first
		return nextSheet != null
	}

	suspend fun codeOf(kit: EmergencyKit) = core.codeOf(kit)

	/** Core compares, and tells the Server only that somebody has looked at the sheet. Answers with what is wrong. */
	suspend fun checkKit(lastCharacters: String): Int? =
		when (val outcome = core.request(RuntimeRequest.CheckEmergencyKit(accountId = accountId, lastCharacters = lastCharacters))) {
			is RuntimeOutcome.Failed -> outcome.value.code.text
			is RuntimeOutcome.Succeeded ->
				if ((outcome.value as RuntimeResponse.EmergencyKitChecked).isRight) null.also { viewModelScope.launch { loadUser() } } else R.string.kit_check_wrong
		}

	suspend fun changeName(name: String): RuntimeErrorCode? = codeOf(core.request(RuntimeRequest.ChangeName(accountId, name)))

	suspend fun rename(device: DeviceSession, name: String): RuntimeErrorCode? =
		codeOf(core.request(RuntimeRequest.RenameDeviceSession(accountId = accountId, deviceName = name, sessionId = device.id))).also { loadDevices() }

	/** Answers whether it worked. When not, that is said. */
	suspend fun signOut(device: DeviceSession): Boolean {
		val outcome = core.request(RuntimeRequest.RevokeDeviceSession(accountId = accountId, sessionId = device.id))
		loadDevices()
		val problem = codeOf(outcome)?.text ?: R.string.device_is_this_one.takeIf { (outcome as RuntimeOutcome.Succeeded).value is RuntimeResponse.CurrentDeviceSessionRevokeRefused }
		problem?.let { say(words.get(it), isProblem = true) }
		return problem == null
	}

	fun say(text: String, isProblem: Boolean = false) = messages.say(Message(text, isProblem, about = setOf(accountId)))

	fun say(@StringRes text: Int, isProblem: Boolean = false) = say(words.get(text), isProblem)

	private fun codeOf(outcome: RuntimeOutcome) = (outcome as? RuntimeOutcome.Failed)?.value?.code
}
