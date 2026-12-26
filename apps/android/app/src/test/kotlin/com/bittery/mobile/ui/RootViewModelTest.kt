package com.bittery.mobile.ui

import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.ui.root.Root
import com.bittery.mobile.ui.root.RootViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class RootViewModelTest {
	private class Pointer(id: String? = null) : ActiveAccount {
		override val id = MutableStateFlow(id)

		var kept: Set<String>? = null

		override fun choose(accountId: String) {
			id.value = accountId
		}

		override fun keepOnly(accountIds: Set<String>) {
			kept = accountIds
		}
	}

	private val dispatcher = UnconfinedTestDispatcher()

	@Before fun setUp() = Dispatchers.setMain(dispatcher)

	@After fun tearDown() = Dispatchers.resetMain()

	private fun TestScope.watch(core: FakeCore, pointer: ActiveAccount = Pointer()) =
		RootViewModel(core, pointer).also { model -> backgroundScope.launch(dispatcher) { model.root.collect {} } }

	@Test
	fun `a locked Account opens and locks again`() = runTest(dispatcher) {
		val core = FakeCore()
		val model = watch(core)
		assertEquals(Root.Unlock(FakeCore.lena, listOf(FakeCore.lena)), model.root.value)
		core.request(RuntimeRequest.QuickUnlock("lena", "richtig"))
		assertEquals("lena", (model.root.value as Root.Main).account.accountId)
		core.request(RuntimeRequest.Lock("lena"))
		assertEquals(Root.Unlock(FakeCore.lena, listOf(FakeCore.lena)), model.root.value)
	}

	@Test
	fun `whoever comes back after a while finds the page that they left`() = runTest(dispatcher) {
		val open = FakeCore.lena.copy(access = AccountAccessState.Unlocked)
		val model = RootViewModel(FakeCore(open), Pointer())
		launch { model.root.first { it is Root.Main } }.join()
		advanceTimeBy(60_000)
		val seen = mutableListOf<Root>()
		backgroundScope.launch(dispatcher) { model.root.collect(seen::add) }
		assertEquals(listOf<Root>(Root.Main(open, listOf(open))), seen)
	}

	@Test
	fun `without an Account somebody signs in`() = runTest(dispatcher) {
		assertEquals(Root.SignIn(null), watch(FakeCore(*emptyArray())).root.value)
	}

	@Test
	fun `the pointer chooses, and one that is gone counts as none`() = runTest(dispatcher) {
		val jonas = FakeCore.lena.copy(accountId = "jonas", access = AccountAccessState.Unlocked)
		val core = FakeCore(FakeCore.lena, jonas)
		val all = listOf(FakeCore.lena, jonas)
		assertEquals(Root.Main(jonas, all), watch(core, Pointer("jonas")).root.value)
		val gone = Pointer("gone")
		val model = watch(core, gone)
		assertEquals("nothing is left here of the others", setOf("lena", "jonas"), gone.kept)
		assertEquals(Root.Unlock(FakeCore.lena, all), model.root.value)
		model.choose("jonas")
		assertEquals(Root.Main(jonas, all), model.root.value)
	}

	@Test
	fun `one more Account can be added, and nothing opens by itself after a lock by hand`() = runTest(dispatcher) {
		val jonas = FakeCore.lena.copy(accountId = "jonas", access = AccountAccessState.Unlocked)
		val model = watch(FakeCore(jonas))
		model.addAccount(true)
		assertEquals(Root.SignIn(null, isOneMore = true), model.root.value)
		model.addAccount(false)
		model.lock((model.root.value as Root.Main).all)
		advanceUntilIdle()
		assertTrue(model.root.value is Root.Unlock)
		assertTrue(model.isLockedByHand)
	}

	@Test
	fun `a Device that was signed out elsewhere asks for the sign-in once its Account is closed`() = runTest(dispatcher) {
		val ending = FakeCore.lena.copy(access = AccountAccessState.Unlocked, waitingReason = AccountWaitingReason.DeviceSignedOut)
		val core = FakeCore(ending)
		val model = watch(core)
		// Core knows the reason a moment earlier.
		assertEquals(Root.Main(ending, listOf(ending)), model.root.value)
		core.request(RuntimeRequest.SignOut("lena"))
		val ended = ending.copy(access = AccountAccessState.SignedOut)
		assertEquals(Root.SignIn(ended, listOf(ended)), model.root.value)
	}

	@Test
	fun `whoever the Server opens no more reads why, until another Account is chosen`() = runTest(dispatcher) {
		val jonas = FakeCore.lena.copy(accountId = "jonas", access = AccountAccessState.SignedOut)
		val core = FakeCore(FakeCore.lena, jonas)
		val model = watch(core)
		model.noteRefusal(RuntimeErrorCode.AccountDeleted)
		assertEquals("this page says it itself", Root.Unlock(FakeCore.lena, listOf(FakeCore.lena, jonas)), model.root.value)
		core.request(RuntimeRequest.SignOut("lena"))
		assertEquals(RuntimeErrorCode.AccountDeleted, (model.root.value as Root.SignIn).refusal)
		model.choose("jonas")
		assertEquals(null, (model.root.value as Root.SignIn).refusal)
	}

	@Test
	fun `an Account that is still here can be reached past two that are not, and a deleted one leaves the phone`() = runTest(dispatcher) {
		val out = FakeCore.lena.copy(access = AccountAccessState.SignedOut, waitingReason = AccountWaitingReason.DeviceSignedOut)
		val deleted = out.copy(accountId = "jonas", waitingReason = AccountWaitingReason.AccountDeleted)
		val mila = FakeCore.lena.copy(accountId = "mila")
		val all = listOf(out, deleted, mila)
		val core = FakeCore(*all.toTypedArray())
		assertEquals("the one that somebody had chosen is gone", Root.Unlock(mila, all), watch(core, Pointer("gone")).root.value)
		val model = watch(core, Pointer("lena"))
		assertEquals("the page names all of them", Root.SignIn(out, all), model.root.value)
		model.choose("jonas")
		assertTrue(core.requests.isEmpty())
		model.choose("mila")
		assertEquals(Root.Unlock(mila, all), model.root.value)
		assertEquals(listOf<RuntimeRequest>(RuntimeRequest.RemoveAccount("jonas")), core.requests)
	}

	@Test
	fun `whoever has a new kit sees it, although their Account is open by then`() = runTest(dispatcher) {
		val core = FakeCore()
		val model = watch(core)
		model.startRecovery()
		core.request(RuntimeRequest.QuickUnlock("lena", "das neue"))
		assertTrue((model.root.value as Root.Unlock).isRecovering)
		model.endRecovery()
		assertTrue(model.root.value is Root.Main)
	}

	@Test
	fun `a Server with a new address asks for it, and whoever turns back goes on as before`() = runTest(dispatcher) {
		val closed = FakeCore.lena.copy(access = AccountAccessState.Unlocked, waitingReason = AccountWaitingReason.ServerClosed)
		val model = watch(FakeCore(closed))
		assertEquals("nothing is lost", Root.Main(closed, listOf(closed)), model.root.value)
		model.enterNewAddress("lena")
		assertEquals(Root.SignIn(closed, isOneMore = true), model.root.value)
		model.addAccount(false)
		assertEquals(Root.Main(closed, listOf(closed)), model.root.value)
		model.enterNewAddress("lena")
		model.choose("lena")
		assertEquals(Root.Main(closed, listOf(closed)), model.root.value)
	}

	@Test
	fun `storage that cannot be read is told apart from an empty Device and can come back`() = runTest(dispatcher) {
		val core = FakeCore().apply { failure = RuntimeErrorCode.StorageUnavailable }
		val model = watch(core)
		assertEquals(Root.BrokenStorage, model.root.value)
		core.request(RuntimeRequest.ResetLocalData)
		model.retry()
		assertEquals(Root.Unlock(FakeCore.lena, listOf(FakeCore.lena)), model.root.first { it != Root.Loading })
	}
}
