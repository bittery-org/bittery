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
	fun `Core locks all Accounts together, after the time of the one that somebody used`() = runTest {
		val core = FakeCore(open, jonas).apply {
			timeouts["lena"] = 3_600_000
			timeouts["jonas"] = 600_000
		}
		val idleness = idleness(core, chosen = "lena")
		assertEquals(3_600_000L, idleness.leave())
		clock = 600_000
		assertEquals(3_000_000L, idleness.untilNextLock())
		assertEquals("the page of a locked one is open", 3_000_000L, idleness(FakeCore(FakeCore.lena, jonas).apply { timeouts["lena"] = 3_600_000 }, chosen = "lena").untilNextLock())
	}

	@Test
	fun `whoever changes to another Account uses that one at once`() = runTest {
		val core = FakeCore(open, jonas)
		val pointer = Pointer("lena")
		val idleness = Idleness(core, pointer) { clock }
		idleness.use()
		pointer.choose("jonas")
		idleness.use()
		assertEquals(listOf("lena", "jonas"), core.uses())
	}

	@Test
	fun `nothing is planned when everything is locked, or when somebody never wants a Lock`() = runTest {
		assertNull(idleness(FakeCore(FakeCore.lena)).leave())
		assertNull(idleness(FakeCore(open).apply { timeouts["lena"] = -1 }).leave())
	}
}
