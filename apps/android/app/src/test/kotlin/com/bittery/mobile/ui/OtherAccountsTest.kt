package com.bittery.mobile.ui

import com.bittery.mobile.OtherAccounts
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.AccountUnlockResult
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class OtherAccountsTest {
	/** Jonas has the same master password as Lena, and Mila has another one. */
	private class Phone : CoreClient {
		val tried = mutableListOf<List<String>>()

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			val ids = (request as RuntimeRequest.QuickUnlockAccounts).accountIds.also(tried::add)
			val answers = ids.map { AccountUnlockResult(it, RuntimeErrorCode.CredentialsRejected.takeIf { _ -> it == "mila" }) }
			return RuntimeOutcome.Succeeded(RuntimeResponse.AccountsUnlocked(answers))
		}

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
	}

	private fun account(id: String) =
		FakeCore.lena.copy(accountId = id, displayIdentity = FakeCore.lena.displayIdentity?.copy(email = "$id@brandt.example"))

	@Test
	fun `one password opens whoever has the same, and nobody is tried twice in vain`() =
		runTest(UnconfinedTestDispatcher()) {
			val phone = Phone()
			val stillLocked = mutableListOf<String>()
			val others = OtherAccounts(phone, backgroundScope, stillLocked::add)
			val all = listOf(account("lena"), account("jonas"), account("mila"))
			others.open("lena", all, "richtig")
			others.open("lena", all, "richtig")
			assertEquals(listOf(listOf("jonas", "mila"), listOf("jonas")), phone.tried)
			assertEquals(List(2) { "mila@brandt.example" }, stillLocked)
		}
}
