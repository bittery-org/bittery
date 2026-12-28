package com.bittery.mobile.ui.settings

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.platform.LocalNetwork
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What is set on this phone. Everything is `null` until Core has said it. */
data class DeviceSettings(
	/** After how long without use Bittery locks itself. Negative for never, and nothing as soon as somebody leaves it. */
	val lockAfter: Duration? = null,
	/** `null` also where there is nothing that knows a finger or a face. */
	val fingerprint: Fingerprint? = null,
	/** After how long the master password is asked for again. */
	val reentryAfter: Duration? = null,
	/** What Core has refused last. */
	val problem: RuntimeErrorCode? = null,
	val routes: List<String>? = null,
	val isCheckingRoute: Boolean = false,
	val routeInvalid: Boolean = false,
)

enum class Fingerprint { NotSetUp, Off, On }

class SettingsViewModel(private val core: CoreClient, private val accountId: String) : ViewModel() {
	private val state = MutableStateFlow(DeviceSettings())
	val settings: StateFlow<DeviceSettings> = state

	/** Also after somebody was in the settings of Android, where fingers are set up. */
	fun look() {
		viewModelScope.launch {
			show(core.request(RuntimeRequest.LocalSecuritySettings(accountId)))
			show(core.request(RuntimeRequest.BiometricAvailability(listOf(accountId))))
			show(core.request(RuntimeRequest.ReadServerRoutes(accountId)))
		}
	}

	fun lockAfter(time: Duration) = change(RuntimeRequest.SetInactivityTimeout(accountId, time.inWholeMilliseconds.toString()))

	fun reentryAfter(time: Duration) = change(RuntimeRequest.SetMasterPasswordReentryPeriod(time.inWholeMilliseconds.toString()))

	fun useFingerprint(isWanted: Boolean) = change(RuntimeRequest.SetBiometricEnabled(accountId, isWanted))

	fun loadIcons(isWanted: Boolean) = change(RuntimeRequest.SetWebsiteIcons(accountId, isWanted))

	suspend fun scannedRoute(code: String): String? {
		val outcome = core.request(RuntimeRequest.ReadServerCode(code))
		return ((outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.ServerCodeRead)?.address
	}

	// This can contain the door. Hold it only until the permission answer, outside saved state.
	internal class Candidate(val address: String, val needsPermission: Boolean)

	internal suspend fun prepareRoute(address: String, network: LocalNetwork): Candidate? {
		val outcome = core.request(RuntimeRequest.InspectServerRoute(accountId, address))
		val host = ((outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.ServerRouteHost)?.host
		if (host == null) {
			val code = (outcome as? RuntimeOutcome.Failed)?.value?.code
			state.update {
				if (code == RuntimeErrorCode.AuthenticationUnavailable) it.copy(routeInvalid = true)
				else it.copy(problem = code)
			}
			return null
		}
		return Candidate(address, network.isClosedFor(host))
	}

	suspend fun changeRoute(address: String, remove: Boolean): Boolean {
		if (state.value.isCheckingRoute) return false
		state.update { it.copy(isCheckingRoute = true, routeInvalid = false) }
		try {
			val outcome = core.request(RuntimeRequest.ChangeServerRoute(accountId, address, remove))
			if (outcome is RuntimeOutcome.Failed) {
				state.update {
					if (outcome.value.code == RuntimeErrorCode.AuthenticationUnavailable) it.copy(routeInvalid = true)
					else it.copy(problem = outcome.value.code)
				}
				return false
			}
			show(outcome)
			return true
		} finally {
			state.update { it.copy(isCheckingRoute = false) }
		}
	}

	fun forgetProblem() = state.update { it.copy(problem = null) }

	private fun change(request: RuntimeRequest) {
		viewModelScope.launch {
			val outcome = core.request(request)
			if (outcome is RuntimeOutcome.Failed) state.update { it.copy(problem = outcome.value.code) }
			look()
		}
	}

	private fun show(outcome: RuntimeOutcome) {
		when (val answer = (outcome as? RuntimeOutcome.Succeeded)?.value) {
			is RuntimeResponse.ServerRoutes -> state.update { it.copy(routes = answer.origins) }
			is RuntimeResponse.LocalSecuritySettings ->
				state.update {
					it.copy(
						lockAfter = answer.inactivityTimeoutMs.toLong().milliseconds,
						reentryAfter = answer.masterPasswordReentryPeriodMs.toLong().milliseconds,
					)
				}
			is RuntimeResponse.BiometricAvailability -> {
				val isOn = answer.accounts.find { it.accountId == accountId }?.enabled == true
				val fingerprint =
					when {
						!answer.hardware.hasHardware -> null
						!answer.hardware.isEnrolled -> Fingerprint.NotSetUp
						isOn -> Fingerprint.On
						else -> Fingerprint.Off
					}
				state.update { it.copy(fingerprint = fingerprint) }
			}
			else -> Unit
		}
	}
}
