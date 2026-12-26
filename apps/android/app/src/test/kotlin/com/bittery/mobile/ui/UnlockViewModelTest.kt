package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.lifecycle.ViewModelStore
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.core.protocol.BiometricAccountAvailability
import com.bittery.mobile.core.protocol.BiometricAccountUnlock
import com.bittery.mobile.core.protocol.BiometricFailure
import com.bittery.mobile.core.protocol.BiometricHardware
import com.bittery.mobile.core.protocol.BiometricKind
import com.bittery.mobile.core.protocol.ErrorCode
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageProblem
import com.bittery.mobile.ui.outside.Biometrics
import com.bittery.mobile.ui.outside.Unlock
import com.bittery.mobile.ui.outside.UnlockViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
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
			if (request is RuntimeRequest.QuickUnlock) asked++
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
		val model = UnlockViewModel(RefusingCore(RuntimeError(RuntimeErrorCode.CredentialsRejected, "")), "a", "", asksAtOnce = false)
		model.attempt()
		assertEquals("", model.masterPassword.text.toString())
		assertEquals(Unlock.Refused(R.string.unlock_wrong, 1), model.unlock.value)
		model.attempt()
		model.attempt()
		assertEquals(Unlock.Refused(R.string.unlock_wrong_again, 3), model.unlock.value)
	}

	@Test
	fun `only a wrong password counts as one`() {
		val model = UnlockViewModel(RefusingCore(RuntimeError(RuntimeErrorCode.CredentialsRejected, "")), "a", "", asksAtOnce = false)
		model.unlock()
		model.unlock()
		assertEquals(Unlock.Refused(R.string.master_password_missing, 2), model.unlock.value)
		model.attempt()
		assertEquals(Unlock.Refused(R.string.unlock_wrong, 3), model.unlock.value)
	}

	/** With a new Secret Key the right password never fits again, and trying on does not help. */
	@Test
	fun `after the Session has ended the first wrong password names the way out`() {
		for (isKnownBefore in listOf(true, false)) {
			val model = UnlockViewModel(RefusingCore(RuntimeError(RuntimeErrorCode.CredentialsRejected, "")), "a", "", asksAtOnce = false)
			model.isSessionOver = isKnownBefore
			model.attempt()
			model.isSessionOver = true
			assertEquals(Unlock.Refused(R.string.unlock_wrong_ended, 1), model.unlock.value)
		}
	}

	@Test
	fun `the other Accounts get their turn, also when the page is gone before Core has answered`() = runTest(dispatcher) {
		val core = FakeCore()
		var others: String? = null
		val model = UnlockViewModel(core, "lena", "", asksAtOnce = false, onOpen = { others = it }, clock = { 0 })
		val page = ViewModelStore().apply { put("page", model) }
		advanceUntilIdle()
		model.masterPassword.setTextAndPlaceCursorAtEnd("correct horse")
		model.unlock()
		page.clear()
		advanceUntilIdle()
		assertEquals("correct horse", others)
	}

	@Test
	fun `a pause counts down, and nothing is asked meanwhile`() = runTest(dispatcher) {
		val problem = TeamPageProblem(code = ErrorCode.RateLimited, message = "", requestId = "", retryAfterSeconds = 2, retryable = true, status = 429)
		val core = RefusingCore(RuntimeError(RuntimeErrorCode.RateLimited, "", problem))
		var slept = 0L
		val model = UnlockViewModel(core, "a", "", asksAtOnce = false, clock = { testScheduler.currentTime + slept })
		model.attempt()
		assertEquals(Unlock.Paused(2), model.unlock.value)
		model.attempt()
		assertEquals(1, core.asked)
		advanceTimeBy(2_001)
		assertEquals(Unlock.Rested, model.unlock.value)
		// The app sleeps through the next one, and no `delay` counts that.
		model.attempt()
		slept = 60_000
		advanceTimeBy(1_001)
		assertEquals(Unlock.Rested, model.unlock.value)
	}

	/** The finger of Lena, or nobody's. */
	private class Finger(var answer: BiometricFailure?) : CoreClient {
		var prompts = 0

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome =
			RuntimeOutcome.Succeeded(
				when (request) {
					is RuntimeRequest.BiometricAvailability ->
						RuntimeResponse.BiometricAvailability(
							listOf(BiometricAccountAvailability("a", enabled = true, failure = null)),
							BiometricHardware(hasHardware = true, isEnrolled = true, kind = BiometricKind.Fingerprint),
							"0",
						)
					is RuntimeRequest.BiometricUnlock -> {
						prompts++
						RuntimeResponse.BiometricUnlock(listOf(BiometricAccountUnlock("a", answer)))
					}
					else -> error("not asked here: $request")
				},
			)

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
	}

	@Test
	fun `the prompt comes by itself once, but not after a lock by hand`() {
		val core = Finger(BiometricFailure.Cancelled)
		val model = UnlockViewModel(core, "a", "", asksAtOnce = true)
		// Whoever closes the prompt wants to type. That is no mistake.
		assertEquals(1 to Unlock.Asking, core.prompts to model.unlock.value)
		assertEquals(Biometrics.Ready, model.biometrics.value)
		core.answer = BiometricFailure.Failed
		model.unlockWithBiometrics()
		assertEquals(Unlock.Refused(R.string.unlock_biometric_failed, 1), model.unlock.value)
		UnlockViewModel(core, "a", "", asksAtOnce = false)
		assertEquals(2, core.prompts)
	}

	@Test
	fun `an Account that the Server has locked is told to whoever stays, because this page goes`() = runTest(dispatcher) {
		var why: RuntimeErrorCode? = null
		val model = UnlockViewModel(RefusingCore(RuntimeError(RuntimeErrorCode.AccountLocked, "")), "a", "", asksAtOnce = false, onRefused = { why = it })
		model.masterPassword.setTextAndPlaceCursorAtEnd("richtig")
		model.unlock()
		assertEquals(RuntimeErrorCode.AccountLocked, why)
		assertEquals(R.string.error_account_locked, (model.unlock.value as Unlock.Refused).problem)
	}
}
