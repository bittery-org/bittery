package com.bittery.mobile.ui.outside

import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.platform.LocalNetwork
import com.bittery.mobile.ui.kit.PrintedKey
import com.bittery.mobile.ui.text
import java.net.URI
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** A new phone: where the Server is, and then three short questions. */
enum class SignInStep { Server, Email, SecretKey, Password }

data class SignIn(
	val isWorking: Boolean = false,
	@StringRes val problem: Int? = null,
	/** The way to the Server is not encrypted, and the person has to agree. */
	val needsConsent: Boolean = false,
	val allowsPlainHttp: Boolean = false,
	/** The Server is in the network of the person, and Android asks before the app may reach it. */
	val asksForLocalNetwork: Boolean = false,
	/** The answer was no. Only the settings of Android change that. */
	val isLocalNetworkRefused: Boolean = false,
	val serverUrl: String? = null,
	/** How the Secret Key begins. Whoever has two kits sees which one is meant. */
	val keyBegins: String? = null,
	/** A kit that names another Server or address than the person did. It waits for an answer. */
	val otherKit: OtherKit? = null,
)

/** What of a kit does not fit the sign-in, and its key. */
class OtherKit(val key: String, val email: String?, val server: String?)

/** How the Server stands on the Emergency Kit. */
fun serverOnKit(serverUrl: String) = URI(serverUrl).run { rawAuthority + rawPath.trimEnd('/') }

class SignInViewModel(
	private val core: CoreClient,
	/** An Account that is here and only needs its Secret Key again. */
	known: AccountDisplayIdentity?,
	private val localNetwork: LocalNetwork,
	private val onSignedIn: (accountId: String) -> Unit,
) : ViewModel() {
	val address = TextFieldState(known?.serverUrl?.removePrefix("https://").orEmpty())
	val email = TextFieldState(known?.email.orEmpty())

	/** Both only here, and only until this page is left. */
	val secretKey = TextFieldState()
	val masterPassword = TextFieldState()

	val steps = mutableStateListOf(SignInStep.Server)
	private val state = MutableStateFlow(SignIn())
	val signIn: StateFlow<SignIn> = state

	init {
		// What was wrong is no longer said once somebody corrects it.
		viewModelScope.launch {
			merge(*listOf(address, email, secretKey, masterPassword).map { snapshotFlow { it.text }.drop(1) }.toTypedArray())
				.collect { state.update { it.copy(problem = null) } }
		}
		viewModelScope.launch {
			snapshotFlow { address.text }.drop(1).collect { state.update { it.copy(needsConsent = false, allowsPlainHttp = false, isLocalNetworkRefused = false) } }
		}
	}

	fun allowPlainHttp(isAllowed: Boolean) = state.update { it.copy(allowsPlainHttp = isAllowed) }

	/** After Android has asked. */
	fun answerLocalNetwork(isAllowed: Boolean) {
		state.update { it.copy(asksForLocalNetwork = false) }
		if (isAllowed) return next()
		refuse(R.string.mobile_local_network_refused)
		state.update { it.copy(isLocalNetworkRefused = true) }
	}

	fun back() {
		if (state.value.isWorking) return
		state.update { it.copy(problem = null) }
		if (steps.size > 1) steps.removeAt(steps.lastIndex)
	}

	fun next() {
		if (state.value.isWorking) return
		when (steps.last()) {
			SignInStep.Server -> findServer()
			SignInStep.Email -> takeEmail()
			SignInStep.SecretKey -> takeSecretKey()
			SignInStep.Password -> signIn()
		}
	}

	/** From the camera. Answers whether [text] is a kit. */
	suspend fun readCode(text: String): Boolean {
		val answer = core.request(RuntimeRequest.ReadEmergencyKit(text)) as? RuntimeOutcome.Succeeded
		val kit = (answer?.value as? RuntimeResponse.EmergencyKitRead)?.kit ?: return false
		take(kit)
		return true
	}

	/** From a file. [read] gives the text that Bittery put into it. */
	fun readFile(read: suspend () -> String?) = work {
		val text = read()
		if (text == null || !readCode(text)) refuse(R.string.kit_read_no_kit)
	}

	/** Takes the key of a kit that does not fit, or leaves it. */
	fun answerOtherKit(isWanted: Boolean) {
		val other = state.value.otherKit ?: return
		state.update { it.copy(otherKit = null) }
		if (isWanted) secretKey.setTextAndPlaceCursorAtEnd(other.key)
	}

	/** The other key on the sheet is not kept. */
	private fun take(kit: EmergencyKit) {
		val key = kit.secretKey ?: return refuse(R.string.kit_read_no_secret)
		val email = kit.email.takeIf { it != writtenEmail().lowercase() }
		val server = serverOnKit(kit.serverUrl).takeIf { it != serverOnKit(state.value.serverUrl.orEmpty()) }
		if (email == null && server == null) secretKey.setTextAndPlaceCursorAtEnd(key)
		else state.update { it.copy(otherKit = OtherKit(key, email, server)) }
	}

	fun writtenEmail() = email.text.trim().toString()

	private fun findServer() = work {
		if (localNetwork.isClosedFor(address.text.toString())) return@work state.update { it.copy(asksForLocalNetwork = true) }
		val request = RuntimeRequest.FindServer(address.text.toString(), state.value.allowsPlainHttp)
		when (val answer = core.request(request)) {
			is RuntimeOutcome.Failed -> refuse(answer.value.code.text)
			is RuntimeOutcome.Succeeded ->
				when (val found = (answer.value as RuntimeResponse.ServerSearched).answer) {
					is ServerSearch.Found -> {
						state.update { it.copy(serverUrl = found.serverUrl) }
						steps += SignInStep.Email
					}
					ServerSearch.NotEncrypted -> state.update { it.copy(needsConsent = true) }
					ServerSearch.NoBittery -> refuse(R.string.server_step_nobody)
					ServerSearch.Silent -> refuse(R.string.mobile_server_silent)
				}
		}
	}

	private fun takeEmail() {
		if (!EMAIL.matches(writtenEmail())) return refuse(R.string.sign_in_email_invalid)
		steps += SignInStep.SecretKey
		// It only helps. The page works without it.
		viewModelScope.launch {
			val now = state.value
			val request =
				RuntimeRequest.ReadSecretKeyHint(writtenEmail(), now.allowsPlainHttp, now.serverUrl.orEmpty())
			val answer = core.request(request) as? RuntimeOutcome.Succeeded
			state.update { it.copy(keyBegins = (answer?.value as? RuntimeResponse.SecretKeyHintRead)?.hint) }
		}
	}

	private fun takeSecretKey() {
		val key = secretKey.text.toString()
		when {
			key.startsWith(PrintedKey.Recovery.prefix) -> refuse(R.string.sign_in_key_other)
			PrintedKey.Secret.missing(key) > 0 -> Unit
			!PrintedKey.Secret.hasOnlyItsSigns(key) -> refuse(R.string.key_mistyped)
			else -> steps += SignInStep.Password
		}
	}

	private fun signIn() {
		if (masterPassword.text.isEmpty()) return refuse(R.string.master_password_missing)
		val now = state.value
		val request =
			RuntimeRequest.SignIn(
				email = writtenEmail(),
				insecureTransportConfirmed = now.allowsPlainHttp,
				masterPassword = masterPassword.text.toString(),
				secretKey = secretKey.text.toString(),
				serverUrl = now.serverUrl.orEmpty(),
			)
		masterPassword.clearText()
		work {
			when (val answer = core.request(request)) {
				is RuntimeOutcome.Succeeded -> onSignedIn((answer.value as RuntimeResponse.SignedIn).accountId)
				is RuntimeOutcome.Failed ->
					refuse(
						if (answer.value.code == RuntimeErrorCode.CredentialsRejected) R.string.sign_in_wrong
						else answer.value.code.text,
					)
			}
		}
	}

	private fun refuse(@StringRes problem: Int) = state.update { it.copy(problem = problem) }

	private fun work(action: suspend () -> Unit) {
		state.update { it.copy(isWorking = true, problem = null, isLocalNetworkRefused = false) }
		viewModelScope.launch {
			try {
				action()
			} finally {
				state.update { it.copy(isWorking = false) }
			}
		}
	}

	override fun onCleared() {
		secretKey.clearText()
		masterPassword.clearText()
	}

	private companion object {
		/** Enough to notice a slip. The Server decides. */
		val EMAIL = Regex("[^\\s@]+@[^\\s@]+\\.[^\\s@]+")
	}
}
