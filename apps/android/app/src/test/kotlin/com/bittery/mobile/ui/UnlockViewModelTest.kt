package com.bittery.mobile.ui

import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ErrorCode
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.TeamPageProblem
import com.bittery.mobile.ui.outside.Unlock
import com.bittery.mobile.ui.outside.UnlockViewModel
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class UnlockViewModelTest {
	private class RefusingCore(val error: RuntimeError) : CoreClient {
		var asked = 0

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			asked++
			return RuntimeOutcome.Failed(error)
		}

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
	}

	private val dispatcher = UnconfinedTestDispatcher()

	@Before fun setUp() = Dispatchers.setMain(dispatcher)

	@After fun tearDown() = Dispatchers.resetMain()

	private fun UnlockViewModel.attempt() {
		masterPassword.setTextAndPlaceCursorAtEnd("correct horse")
		unlock()
	}

	@Test
	fun `a wrong password is gone from the field, and the third one gets more help`() {
		val model = UnlockViewModel(RefusingCore(RuntimeError(RuntimeErrorCode.CredentialsRejected, "")), "a")
		model.attempt()
		assertEquals("", model.masterPassword.text.toString())
		assertEquals(Unlock.Refused(R.string.unlock_wrong, 1), model.unlock.value)
		model.attempt()
		model.attempt()
		assertEquals(Unlock.Refused(R.string.unlock_wrong_again, 3), model.unlock.value)
	}

	@Test
	fun `a pause counts down, and nothing is asked meanwhile`() = runTest(dispatcher) {
		val problem = TeamPageProblem(ErrorCode.RateLimited, emptyList(), "", "", 2, true, 429)
		val core = RefusingCore(RuntimeError(RuntimeErrorCode.RateLimited, "", problem))
		val model = UnlockViewModel(core, "a")
		model.attempt()
		assertEquals(Unlock.Paused(2), model.unlock.value)
		model.attempt()
		assertEquals(1, core.asked)
		advanceTimeBy(2_001)
		assertEquals(Unlock.Rested, model.unlock.value)
	}
}
