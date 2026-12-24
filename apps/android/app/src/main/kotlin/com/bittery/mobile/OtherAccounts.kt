package com.bittery.mobile

import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.settings.label
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Many people have one master password for all their Accounts, so one is enough for the whole phone. */
class OtherAccounts(
	private val core: CoreClient,
	private val scope: CoroutineScope,
	/** Nobody may believe that it was all of them. */
	private val onStillLocked: (names: String) -> Unit,
) {
	/**
	 * The ones that have refused the password of another one, until the app starts again. Each wrong attempt
	 * counts at their Server, so nobody tries it a second time on its own.
	 */
	private val refused = mutableSetOf<String>()

	fun open(besidesId: String, all: List<AccountStatus>, masterPassword: String) {
		val locked = all.filter { it.accountId != besidesId && it.access == AccountAccessState.Locked }
		if (locked.isEmpty()) return
		scope.launch {
			val ids = locked.map(AccountStatus::accountId).filterNot(refused::contains)
			val opened = if (ids.isEmpty()) emptySet() else unlock(ids, masterPassword)
			val names = locked.filter { it.accountId !in opened }.joinToString { it.label(all) }
			if (names.isNotEmpty()) onStillLocked(names)
		}
	}

	private suspend fun unlock(ids: List<String>, masterPassword: String): Set<String> {
		val outcome = core.request(RuntimeRequest.QuickUnlockAccounts(ids, masterPassword)) as? RuntimeOutcome.Succeeded
		val answers = (outcome?.value as? RuntimeResponse.AccountsUnlocked)?.accounts.orEmpty()
		refused += answers.filter { it.failure == RuntimeErrorCode.CredentialsRejected }.map { it.accountId }
		return answers.filter { it.failure == null }.map { it.accountId }.toSet()
	}
}
