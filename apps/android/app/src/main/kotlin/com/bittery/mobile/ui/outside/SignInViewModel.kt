package com.bittery.mobile.ui.outside

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.core.read
import com.bittery.mobile.platform.LocalNetwork
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.kit.KeyEntry
import com.bittery.mobile.ui.kit.PrintedKey
import com.bittery.mobile.ui.sharing.EMAIL
import com.bittery.mobile.ui.text
import java.net.URI
import javax.crypto.SecretKey
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A new phone: where the Server is, and then three short questions. */
enum class SignInStep { Server, Email, SecretKey, Password }

data class SignIn(
	val isWorking: Boolean = false,
	@StringRes val problem: Int? = null,
	/** The way to the Server is not encrypted, and the person has to agree. */
	val needsConsent: Boolean = false,
	val allowsPlainHttp: Boolean = false,
	val needsKeyConfirmation: Boolean = false,
	val confirmsKey: Boolean = false,
	/** The Server is in the network of the person, and Android asks before the app may reach it. */
	val asksForLocalNetwork: Boolean = false,
	/** The answer was no. Only the settings of Android change that. */
	val isLocalNetworkRefused: Boolean = false,
	/** Its whole address, for Core alone. */
	val serverUrl: String? = null,
	val sendsMail: Boolean = true,
	/** How the Secret Key begins. Whoever has two kits sees which one is meant. */
	val keyBegins: String? = null,
)

/**
 * The Server as it is shown and compared. What stands behind the # of its whole address opens it, so that is
 * never on the screen, and a kit with an old one still belongs to the same Server.
 */
fun nameOfServer(address: String): String {
	val place = URI(address.substringBefore('#'))
	val path = place.rawPath.orEmpty().trimEnd('/')
	return place.rawAuthority + if ('#' in address) path.removeSuffix("/open") else path
}

class SignInViewModel(
	private val core: CoreClient,
	/** An Account that is here and only needs its Secret Key again. */
	known: AccountDisplayIdentity?,
	private val localNetwork: LocalNetwork,
	private val onSignedIn: (accountId: String) -> Unit,
) : ViewModel() {
	val address = TextFieldState(known?.serverUrl?.removePrefix("https://").orEmpty())

	/** From a code or kit: what the field shows, and the whole address behind it. */
	private var fromCode: Pair<String, String>? = null
	private var replacement: String? = null
	val email = TextFieldState(known?.email.orEmpty())

	private val state = MutableStateFlow(SignIn())

	/** Both only here, and only until this page is left. */
	val secretKey = KeyEntry(core, PrintedKey.Secret, viewModelScope, ::writtenEmail) { state.value.serverUrl.orEmpty() }
	val masterPassword = TextFieldState()

	val steps = mutableStateListOf(SignInStep.Server)
	val signIn: StateFlow<SignIn> = state

	init {
		// What was wrong is no longer said once somebody corrects it.
		viewModelScope.launch {
			merge(*listOf(address, email, masterPassword).map { snapshotFlow { it.text }.drop(1) }.toTypedArray())
				.collect { state.update { it.copy(problem = null) } }
		}
		viewModelScope.launch {
			snapshotFlow { address.text }.drop(1).collect { state.update { it.copy(needsConsent = false, allowsPlainHttp = false, isLocalNetworkRefused = false, needsKeyConfirmation = false, confirmsKey = false) } }
		}
	}

	fun confirmKey(confirmed: Boolean) = state.update { it.copy(confirmsKey = confirmed) }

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
			SignInStep.SecretKey -> if (secretKey.isRight()) steps += SignInStep.Password
			SignInStep.Password -> signIn()
		}
	}

	/** Only the address comes back from Core, even for an Emergency Kit. */
	suspend fun readAddress(text: String): Boolean {
		val server = (core.answer(RuntimeRequest.ReadServerCode(text)) as? RuntimeResponse.ServerCodeRead)?.address ?: return false
		val name = nameOfServer(server)
		val shown = if (server.startsWith("http://")) "http://$name" else name
		replacement = null
		state.update { it.copy(needsKeyConfirmation = false, confirmsKey = false) }
		fromCode = shown to server
		address.setTextAndPlaceCursorAtEnd(shown)
		return true
	}

	fun readAddressFile(read: suspend () -> String?) = work {
		val text = read()
		if (text == null || !readAddress(text)) refuse(R.string.kit_read_no_kit)
	}

	private fun writtenAddress() = address.text.toString().let { written -> fromCode?.takeIf { it.first == written }?.second ?: written }

	/** For somebody who has the kit, but not the password. */
	fun forgotten() = state.value.let { Forgotten(it.serverUrl.orEmpty(), writtenEmail(), it.allowsPlainHttp, it.sendsMail) }

	fun writtenEmail() = email.text.trim().toString()

	private fun findServer() = work {
		if (localNetwork.isClosedFor(writtenAddress())) return@work state.update { it.copy(asksForLocalNetwork = true) }
		val target = writtenAddress()
		val request = if (state.value.needsKeyConfirmation && state.value.confirmsKey && replacement == target) {
			RuntimeRequest.ConfirmServerKey(target)
		} else RuntimeRequest.FindServer(target, state.value.allowsPlainHttp)
		when (val answer = core.request(request)) {
			is RuntimeOutcome.Failed -> refuse(answer.value.code.text)
			is RuntimeOutcome.Succeeded ->
				when (val found = (answer.value as RuntimeResponse.ServerSearched).answer) {
					is ServerSearch.Found -> {
						state.update { it.copy(serverUrl = found.serverUrl, sendsMail = found.sendsMail) }
						steps += SignInStep.Email
					}
					// Without its whole address the Server says no more than that it is there.
					is ServerSearch.Closed ->
						refuse(
							when {
								found.hasSecret -> R.string.closed_refused
								'#' in writtenAddress() -> R.string.closed_cut_off
								else -> R.string.closed_part_missing
							},
						)
					ServerSearch.KeyChanged -> {
						replacement = target
						state.update { it.copy(needsKeyConfirmation = true, confirmsKey = false) }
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
			val answer = core.answer(request) as? RuntimeResponse.SecretKeyHintRead
			state.update { it.copy(keyBegins = answer?.hint) }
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
				secretKey = secretKey.text.text.toString(),
				serverUrl = now.serverUrl.orEmpty(),
			)
		masterPassword.clearText()
		work {
			// The app opens as soon as Core says so, and this page goes with it, often before the answer is here.
			withContext(NonCancellable) {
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
		secretKey.text.clearText()
		masterPassword.clearText()
	}
}
