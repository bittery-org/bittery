package com.bittery.mobile.ui.sharing

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.problem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ShareAccessLog
import com.bittery.mobile.core.protocol.ShareLinkSummary
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** The links that somebody has made for one Item, as the Server knows them. */
class ItemLinks(private val core: CoreClient, private val accountId: String, private val itemId: String, private val scope: CoroutineScope) {
	/** `null` until the Server has answered. */
	var all by mutableStateOf<List<ShareLinkSummary>?>(null)
		private set

	var hasFailed by mutableStateOf(false)
		private set

	/** When each link was opened, for the ones where somebody has asked. `null` while the answer is on its way. */
	val accesses = mutableStateMapOf<String, List<ShareAccessLog>?>()

	init {
		load()
	}

	fun load() {
		hasFailed = false
		scope.launch { read() }
	}

	private suspend fun read() {
		val answer = core.answer(RuntimeRequest.ListItemShareLinks(accountId, itemId)) as? RuntimeResponse.ItemShareLinks
		val links = answer?.links
		hasFailed = links == null
		all = links
	}

	/** Answers with what went wrong. */
	suspend fun revoke(linkId: String): RuntimeErrorCode? {
		val outcome = core.request(RuntimeRequest.RevokeShareLink(accountId, itemId, linkId))
		if (outcome is RuntimeOutcome.Failed) return outcome.value.code
		read()
		return null
	}

	/** Answers with what went wrong. */
	suspend fun toggleAccesses(linkId: String): RuntimeErrorCode? {
		if (linkId in accesses) {
			accesses -= linkId
			return null
		}
		accesses[linkId] = null
		val outcome = core.request(RuntimeRequest.ListShareAccessLogs(accountId, itemId, linkId))
		val logs = ((outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.ShareAccessLogs)?.logs
		if (logs == null) accesses -= linkId else if (linkId in accesses) accesses[linkId] = logs
		return outcome.problem
	}
}
