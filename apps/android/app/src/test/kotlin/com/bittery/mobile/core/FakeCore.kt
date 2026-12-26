package com.bittery.mobile.core

import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.RuntimeStatusProjection
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update

/** A Core of invented people, for the decisions that Kotlin makes. Every master password but `falsch` opens it. */
class FakeCore(vararg accounts: AccountStatus = arrayOf(lena)) : CoreClient {
	private val accounts = MutableStateFlow(accounts.toList())
	var failure: RuntimeErrorCode? = null
	val requests = mutableListOf<RuntimeRequest>()

	/** After how many milliseconds an Account locks. Below 0 is never. */
	val timeouts = mutableMapOf<String, Long>()

	override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> {
		require(observation == ObservationRequest.RuntimeStatus(accountId = null)) { "not observed here: $observation" }
		return accounts.map {
			failure?.let { code -> throw CoreFailure(code) }
			RuntimeProjection.RuntimeStatus(RuntimeStatusProjection(null, it, closed = false, revision = "1"))
		}
	}

	override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
		requests += request
		delay(400)
		return when (request) {
			is RuntimeRequest.QuickUnlock ->
				if (request.masterPassword == "falsch") failed(RuntimeErrorCode.CredentialsRejected)
				else to(request.accountId, AccountAccessState.Unlocked)
			is RuntimeRequest.Lock -> to(request.accountId, AccountAccessState.Locked)
			is RuntimeRequest.RecordActivity -> RuntimeOutcome.Succeeded(RuntimeResponse.ActivityRecorded)
			is RuntimeRequest.LocalSecuritySettings ->
				RuntimeOutcome.Succeeded(RuntimeResponse.LocalSecuritySettings(request.accountId, (timeouts[request.accountId] ?: 600_000).toString(), "2592000000"))
			RuntimeRequest.InspectLocalData -> RuntimeOutcome.Succeeded(RuntimeResponse.LocalData(emptyList()))
			RuntimeRequest.ResetLocalData -> {
				failure = null
				RuntimeOutcome.Succeeded(RuntimeResponse.LocalDataReset)
			}
			else -> failed(RuntimeErrorCode.ConnectionRequired)
		}
	}

	/** Core does it by itself when the Server has ended the Session. */
	fun signOut(accountId: String) {
		to(accountId, AccountAccessState.SignedOut)
	}

	private fun to(accountId: String, access: AccountAccessState): RuntimeOutcome {
		accounts.update { all -> all.map { if (it.accountId == accountId) it.copy(access = access) else it } }
		return RuntimeOutcome.Succeeded(RuntimeResponse.AccessChanged(access, accountId))
	}

	private fun failed(code: RuntimeErrorCode) = RuntimeOutcome.Failed(RuntimeError(code, ""))

	companion object {
		val lena =
			AccountStatus(
				access = AccountAccessState.Locked,
				accountId = "lena",
				displayIdentity =
					AccountDisplayIdentity(
						email = "lena@brandt.example",
						name = "Lena Brandt",
						secretKeyHint = "A3-",
						serverUrl = "https://bittery.brandt.example",
						teamAvatarUrl = null,
						teamName = "Familie Brandt",
					),
				replicaRevision = "1",
			)
	}
}
