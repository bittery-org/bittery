package com.bittery.mobile.ui

import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.platform.Idleness
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class IdlenessTest {
	private class Pointer(id: String?) : ActiveAccount {
		override val id = MutableStateFlow(id)

		override fun choose(accountId: String) {
			id.value = accountId
		}

		override fun keepOnly(accountIds: Set<String>) = Unit
	}

	private var clock = 0L
	private val open = FakeCore.lena.copy(access = AccountAccessState.Unlocked)
	private val jonas = open.copy(accountId = "jonas")

	private fun idleness(core: FakeCore, chosen: String? = null) = Idleness(core, Pointer(chosen)) { clock }

	private fun FakeCore.uses() = requests.filterIsInstance<RuntimeRequest.RecordActivity>().map { it.accountId }

	@Test
	fun `the only Account is locked in time and its use counts, also when nobody ever chose it`() = runTest {
		val core = FakeCore(open).apply { timeouts["lena"] = 300_000 }
		val idleness = idleness(core)
		idleness.use()
		clock = 5_000
		idleness.use()
		assertEquals("once is enough for a while", listOf("lena"), core.uses())
		assertEquals(300_000L, idleness.leave())
	}

	@Test
	fun `of several open Accounts the one with the shortest time comes first, and then the next one`() = runTest {
		val core = FakeCore(open, jonas).apply {
			timeouts["lena"] = 600_000
			timeouts["jonas"] = 300_000
		}
		val idleness = idleness(core, chosen = "lena")
		assertEquals(300_000L, idleness.leave())
		clock = 300_000
		core.request(RuntimeRequest.Lock("jonas"))
		assertEquals(300_000L, idleness.untilNextLock())
	}

	@Test
	fun `nothing is planned when everything is locked, or when somebody never wants a Lock`() = runTest {
		assertNull(idleness(FakeCore(FakeCore.lena)).leave())
		assertNull(idleness(FakeCore(open).apply { timeouts["lena"] = 0 }).leave())
	}
}
