package com.bittery.mobile.ui.vaults

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageMember
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Everybody else in the Team, as the Server knows it. Without a connection nobody is known. */
class TeamPeople(private val core: CoreClient, private val accountId: String, scope: CoroutineScope) {
	var all by mutableStateOf(emptyList<TeamPageMember>())
		private set

	var isUnknown by mutableStateOf(false)
		private set

	init {
		scope.launch {
			val answer = core.request(RuntimeRequest.ReadTeamPage(accountId)) as? RuntimeOutcome.Succeeded
			val page = (answer?.value as? RuntimeResponse.TeamPage)?.page
			all = page?.members?.filter { it.userId != page.user.id }.orEmpty()
			isUnknown = page == null
		}
	}
}
