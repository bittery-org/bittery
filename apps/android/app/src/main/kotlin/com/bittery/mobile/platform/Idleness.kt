package com.bittery.mobile.platform

import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.active
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import kotlinx.coroutines.flow.firstOrNull

/** Core needs no more than this to tell use from no use. The shortest time is five minutes. */
private const val ACTIVITY_EVERY_MS = 10_000L

/** Tells Core that somebody uses the app, and which Account they see. Core knows how long that keeps it open. */
class Idleness(
	private val core: CoreClient,
	private val activeAccount: ActiveAccount,
	/** In milliseconds. It goes on while the phone sleeps. */
	private val now: () -> Long,
) {
	private var reportedAt: Long? = null
	private var reportedFor: String? = null

	/** Somebody touches the screen or types. */
	suspend fun use() {
		val chosen = activeAccount.id.value
		val isJustSaid = chosen == reportedFor && reportedAt?.let { now() - it < ACTIVITY_EVERY_MS } ?: false
		if (isJustSaid) return
		reportedAt = now()
		reportedFor = chosen
		// Without a choice the first Account is the one that somebody sees.
		val account = accounts().active(chosen) ?: return
		core.request(RuntimeRequest.RecordActivity(account.accountId))
	}

	private suspend fun accounts(): List<AccountStatus> {
		val status = core.observeOpen(ObservationRequest.RuntimeStatus(accountId = null)).firstOrNull()
		return (status as RuntimeProjection.RuntimeStatus?)?.value?.accounts.orEmpty()
	}
}
