package com.bittery.mobile.platform

import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.active
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ActivityKind
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.flow.firstOrNull

/** Core needs no more than this to tell use from no use. The shortest time is five minutes. */
private const val ACTIVITY_EVERY_MS = 10_000L

/**
 * Says how long nobody has used the app. Core locks by itself as long as it runs, but Android may freeze the
 * app, and then its keys would lie in memory for longer than somebody wants. So it has to be woken in time.
 */
class Idleness(
	private val core: CoreClient,
	private val activeAccount: ActiveAccount,
	/** In milliseconds. It goes on while the phone sleeps. */
	private val now: () -> Long,
) {
	private var reportedAt: Long? = null
	private var reportedFor: String? = null
	private var leftAt = 0L

	/** Somebody touches the screen or types. */
	suspend fun use() {
		val chosen = activeAccount.id.value
		val isJustSaid = chosen == reportedFor && reportedAt?.let { now() - it < ACTIVITY_EVERY_MS } ?: false
		if (isJustSaid) return
		reportedAt = now()
		reportedFor = chosen
		// Without a choice the first Account is the one that somebody sees.
		val account = accounts().active(chosen) ?: return
		core.request(RuntimeRequest.RecordActivity(account.accountId, ActivityKind.Interaction))
	}

	/** Nobody looks at the app any more. Answers when it has to be woken, or with nothing if there is nothing to lock. */
	suspend fun leave(): Long? {
		leftAt = now()
		return untilNextLock()
	}

	/** Core counts the time of the Account that somebody used last, and then locks all of them. */
	suspend fun untilNextLock(): Long? {
		val accounts = accounts()
		val used = accounts.active(activeAccount.id.value)
		if (used == null || accounts.none { it.access == AccountAccessState.Unlocked }) return null
		val answer = core.request(RuntimeRequest.LocalSecuritySettings(used.accountId)) as? RuntimeOutcome.Succeeded
		val time = (answer?.value as? RuntimeResponse.LocalSecuritySettings)?.inactivityTimeoutMs?.toLong()
		// Below 0 is never.
		if (time == null || time < 0) return null
		return (leftAt + time - now()).coerceAtLeast(0)
	}

	private suspend fun accounts(): List<AccountStatus> {
		val status = core.observeOpen(ObservationRequest.RuntimeStatus(accountId = null)).firstOrNull()
		return (status as RuntimeProjection.RuntimeStatus?)?.value?.accounts.orEmpty()
	}
}
