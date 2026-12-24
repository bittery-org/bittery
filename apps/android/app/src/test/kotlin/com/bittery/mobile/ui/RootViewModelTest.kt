package com.bittery.mobile.ui

import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.ui.root.Root
import com.bittery.mobile.ui.root.RootViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class RootViewModelTest {
	private class Pointer(override var id: String? = null) : ActiveAccount

	private val dispatcher = UnconfinedTestDispatcher()

	@Before fun setUp() = Dispatchers.setMain(dispatcher)

	@After fun tearDown() = Dispatchers.resetMain()

	private fun TestScope.watch(core: FakeCore, pointer: ActiveAccount = Pointer()) =
		RootViewModel(core, pointer).also { model -> backgroundScope.launch(dispatcher) { model.root.collect {} } }

	@Test
	fun `a locked Account opens and locks again`() = runTest(dispatcher) {
		val core = FakeCore()
		val model = watch(core)
		assertEquals(Root.Unlock(FakeCore.lena), model.root.value)
		core.request(RuntimeRequest.QuickUnlock("lena", "richtig"))
		assertEquals("lena", (model.root.value as Root.Main).account.accountId)
		core.request(RuntimeRequest.Lock("lena"))
		assertEquals(Root.Unlock(FakeCore.lena), model.root.value)
	}

	@Test
	fun `without an Account somebody signs in`() = runTest(dispatcher) {
		assertEquals(Root.SignIn(null), watch(FakeCore(*emptyArray())).root.value)
	}

	@Test
	fun `the pointer chooses, and one that is gone counts as none`() = runTest(dispatcher) {
		val jonas = FakeCore.lena.copy(accountId = "jonas", access = AccountAccessState.Unlocked)
		val core = FakeCore(FakeCore.lena, jonas)
		assertEquals(Root.Main(jonas), watch(core, Pointer("jonas")).root.value)
		assertEquals(Root.Unlock(FakeCore.lena), watch(core, Pointer("gone")).root.value)
	}

	@Test
	fun `storage that cannot be read is told apart from an empty Device and can come back`() = runTest(dispatcher) {
		val core = FakeCore().apply { failure = RuntimeErrorCode.StorageUnavailable }
		val model = watch(core)
		assertEquals(Root.BrokenStorage, model.root.value)
		core.request(RuntimeRequest.ResetLocalData)
		model.retry()
		assertEquals(Root.Unlock(FakeCore.lena), model.root.first { it != Root.Loading })
	}
}
