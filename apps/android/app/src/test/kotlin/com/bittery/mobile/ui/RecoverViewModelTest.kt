package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.ui.outside.Forgotten
import com.bittery.mobile.ui.outside.NotRecovered
import com.bittery.mobile.ui.outside.RecoverStep
import com.bittery.mobile.ui.outside.RecoverViewModel
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val RECOVERY_KEY = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-34567-ABCDE-FGHIJ"
private const val NEW_RECOVERY_KEY = "R1-ZYXWVU-GHIJKL-MNOPQ-RSTUV-WXYZ2-34567-ABCDE-FGHIJ"
private const val NEW_SECRET_KEY = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"
private const val WHOLE_ADDRESS = "https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb"
private const val PASSWORD = "ein ganz neuer Satz"

@OptIn(ExperimentalCoroutinesApi::class)
class RecoverViewModelTest {
	private val newKit = EmergencyKit("lena@brandt.example", NEW_RECOVERY_KEY, NEW_SECRET_KEY, WHOLE_ADDRESS)
	private var sendsMail = true
	/** What the page before knows about the Server, and what the Server says as soon as it does. */
	private var knownBefore: Boolean? = true
	private var found = CompletableDeferred<Unit>().apply { complete(Unit) }
	private var ofKey: RuntimeOutcome = RuntimeOutcome.Succeeded(RuntimeResponse.RecoveryPrepared(newKit))
	private var ofPassword: RuntimeOutcome = RuntimeOutcome.Succeeded(RuntimeResponse.AccountRecovered("lena"))
	private val asked = mutableListOf<RuntimeRequest>()
	private var done: String? = null
	private val core =
		object : CoreClient {
			override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
				asked += request
				return when (request) {
					is RuntimeRequest.SendRecoveryCode -> RuntimeResponse.RecoveryBegun(codeRequired = sendsMail)
					is RuntimeRequest.VerifyRecovery -> RuntimeResponse.RecoveryCodeChecked(accepted = request.code == "123456")
					is RuntimeRequest.FindServer -> found.await().let { RuntimeResponse.ServerSearched(ServerSearch.Found(sendsMail = true, serverUrl = WHOLE_ADDRESS)) }
					is RuntimeRequest.PrepareRecovery -> return ofKey
					is RuntimeRequest.RecoverAccount -> return ofPassword
					else -> return failed(RuntimeErrorCode.ConnectionRequired)
				}.let { RuntimeOutcome.Succeeded(it) }
			}

			override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
		}
	private val model by lazy {
		val who = Forgotten("https://bittery.brandt.example", "lena@brandt.example", allowsPlainHttp = false, sendsMail = knownBefore)
		RecoverViewModel(core, who, CoroutineScope(Dispatchers.Main), onLeave = {}) { done = it }
	}

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun failed(code: RuntimeErrorCode) = RuntimeOutcome.Failed(RuntimeError(code, ""))

	private fun toTheKey() {
		model.sendCode()
		model.code.setTextAndPlaceCursorAtEnd("123456")
		model.checkCode()
		model.recoveryKey.text.setTextAndPlaceCursorAtEnd(RECOVERY_KEY)
	}

	private fun toTheKit() {
		toTheKey()
		model.checkKey()
		for (field in listOf(model.password.text, model.again)) field.setTextAndPlaceCursorAtEnd(PASSWORD)
		model.takePassword()
		assertEquals(RecoverStep.Kit, model.steps.last())
	}

	@Test
	fun `the new password counts only once the new kit is saved`() {
		toTheKit()
		assertEquals(newKit, model.kit)
		model.noteSaved(false)
		assertEquals(RecoverStep.Kit, model.steps.last())
		model.noteSaved(true)
		model.lastCharacters.setTextAndPlaceCursorAtEnd("ABCDE")
		model.check()
		assertEquals(R.string.kit_check_wrong, model.problem)
		assertTrue(asked.none { it is RuntimeRequest.RecoverAccount })
		model.lastCharacters.setTextAndPlaceCursorAtEnd("WXYZ2")
		model.check()
		assertEquals(RuntimeRequest.RecoverAccount(PASSWORD), asked.single { it is RuntimeRequest.RecoverAccount })
		assertEquals("lena", done)
	}

	@Test
	fun `a Server without mail asks for the Recovery Key and for no code`() {
		sendsMail = false
		model.sendCode()
		assertEquals(listOf(RecoverStep.Email, RecoverStep.RecoveryKey), model.steps.toList())
		assertEquals(listOf(1 to 4, 2 to 4, 4 to 4), listOf(RecoverStep.Email, RecoverStep.RecoveryKey, RecoverStep.Check).map(model::place))
		model.recoveryKey.text.setTextAndPlaceCursorAtEnd(RECOVERY_KEY)
		model.checkKey()
		assertEquals(newKit to RecoverStep.Password, model.kit to model.steps.last())
		assertTrue(asked.none { it is RuntimeRequest.VerifyRecovery })
	}

	@Test
	fun `what the page before thought of the Server does not count once the Server has answered`() {
		knownBefore = null
		found = CompletableDeferred()
		sendsMail = false
		model.sendCode()
		found.complete(Unit)
		assertEquals(2 to 4, model.place(RecoverStep.RecoveryKey))
	}

	@Test
	fun `a key and a password belong to the address that they were written for`() {
		toTheKit()
		repeat(4) { model.back() }
		assertEquals(listOf(RecoverStep.Email), model.steps.toList())
		// Whoever only looks at the address again keeps them.
		model.sendCode()
		assertEquals(RECOVERY_KEY to PASSWORD, model.recoveryKey.text.text.toString() to model.password.text.text.toString())
		model.back()
		model.email.setTextAndPlaceCursorAtEnd("ben@brandt.example")
		model.sendCode()
		assertEquals("" to "", model.recoveryKey.text.text.toString() to model.password.text.text.toString())
	}

	@Test
	fun `a new recovery makes a new kit, because Core has forgotten the one before`() {
		toTheKit()
		repeat(3) { model.back() }
		assertEquals(RecoverStep.Code, model.steps.last())
		sendsMail = false
		model.sendAgain()
		model.checkKey()
		assertEquals(2, asked.count { it is RuntimeRequest.PrepareRecovery })
	}

	@Test
	fun `whoever waits for a code that never comes goes on without it`() {
		model.sendCode()
		model.sendAgain()
		assertTrue(model.isSentAgain)
		sendsMail = false
		model.sendAgain()
		assertEquals(listOf(RecoverStep.Email, RecoverStep.RecoveryKey), model.steps.toList())
		assertEquals(false to (2 to 4), model.isSentAgain to model.place(RecoverStep.RecoveryKey))
	}

	@Test
	fun `whoever goes back keeps the new kit, because it may be saved already`() {
		toTheKit()
		model.noteSaved(true)
		repeat(3) { model.back() }
		assertEquals(RecoverStep.RecoveryKey, model.steps.last())
		model.checkKey()
		assertEquals(RecoverStep.Password, model.steps.last())
		assertEquals(1, asked.count { it is RuntimeRequest.PrepareRecovery })
		model.back()
		model.recoveryKey.text.setTextAndPlaceCursorAtEnd(NEW_RECOVERY_KEY)
		model.checkKey()
		assertEquals("another key, another kit", 2, asked.count { it is RuntimeRequest.PrepareRecovery })
	}

	@Test
	fun `a slip in the new password is found before the new kit`() {
		toTheKey()
		model.checkKey()
		model.password.text.setTextAndPlaceCursorAtEnd(PASSWORD)
		model.again.setTextAndPlaceCursorAtEnd("ein ganz neuer Staz")
		model.takePassword()
		assertTrue(model.isNotTheSame)
		assertEquals(RecoverStep.Password, model.steps.last())
	}

	@Test
	fun `a key that does not fit and a Server that does not answer keep the person at the key`() {
		toTheKey()
		for ((answer, text) in listOf(
			RuntimeOutcome.Succeeded(RuntimeResponse.RecoveryKeyRejected) to R.string.recover_key_rejected,
			failed(RuntimeErrorCode.RateLimited) to RuntimeErrorCode.RateLimited.text,
		)) {
			ofKey = answer
			model.checkKey()
			assertEquals(text, model.recoveryKey.problem)
			assertEquals(RecoverStep.RecoveryKey, model.steps.last())
		}
	}

	@Test
	fun `without an answer the same kit is sent again, and every other end begins anew`() {
		toTheKit()
		model.noteSaved(true)
		ofPassword = failed(RuntimeErrorCode.ConnectionRequired)
		model.checkLater()
		assertEquals(R.string.recover_password_no_connection, model.problem)
		assertEquals(NEW_SECRET_KEY, model.kit?.secretKey)
		for ((code, why) in listOf(RuntimeErrorCode.OutcomeUnknown to NotRecovered.Unknown, RuntimeErrorCode.AuthorityMissing to NotRecovered.NotChanged)) {
			ofPassword = failed(code)
			model.checkLater()
			assertEquals(why, model.ended)
			assertEquals(listOf(RecoverStep.Email), model.steps.toList())
			assertEquals("" to "", model.recoveryKey.text.text.toString() to model.password.text.text.toString())
			assertNull(model.kit)
			toTheKit()
			model.noteSaved(true)
		}
	}
}
