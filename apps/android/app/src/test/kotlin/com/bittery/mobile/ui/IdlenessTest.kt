package com.bittery.mobile.ui

import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.platform.Idleness
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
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
	fun `the use of the only Account counts, also when nobody ever chose it, and once is enough for a while`() = runTest {
		val core = FakeCore(open)
		val idleness = idleness(core)
		idleness.use()
		clock = 5_000
		idleness.use()
		assertEquals(listOf("lena"), core.uses())
		clock = 10_000
		idleness.use()
		assertEquals(listOf("lena", "lena"), core.uses())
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
}
