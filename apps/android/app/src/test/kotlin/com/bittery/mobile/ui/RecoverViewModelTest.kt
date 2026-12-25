package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.FakeCore.Companion.lena
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.RuntimeStatusProjection
import com.bittery.mobile.ui.outside.Forgotten
import com.bittery.mobile.ui.outside.NotRecovered
import com.bittery.mobile.ui.outside.RecoverStep
import com.bittery.mobile.ui.outside.RecoverViewModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

private const val RECOVERY_KEY = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-34567-ABCDE-FGHIJ"
private const val NEW_SECRET_KEY = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"
private const val WHOLE_ADDRESS = "https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb"

@OptIn(ExperimentalCoroutinesApi::class)
class RecoverViewModelTest {
	private var answer = RuntimeOutcome.Succeeded(RuntimeResponse.AccountRecovered(lena.accountId, NEW_SECRET_KEY)) as RuntimeOutcome
	private var done: String? = null
	private val core =
		object : CoreClient {
			override suspend fun request(request: RuntimeRequest): RuntimeOutcome =
				when (request) {
					is RuntimeRequest.SendRecoveryCode -> RuntimeResponse.RecoveryCodeSent
					is RuntimeRequest.VerifyRecovery -> RuntimeResponse.RecoveryCodeChecked(accepted = request.code == "123456")
					is RuntimeRequest.RecoverAccount -> return answer
					is RuntimeRequest.ReadServerAddress -> RuntimeResponse.ServerAddress(WHOLE_ADDRESS, shareLinksOpen = true)
					else -> return RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.ConnectionRequired, ""))
				}.let { RuntimeOutcome.Succeeded(it) }

			override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> =
				flowOf(RuntimeProjection.RuntimeStatus(RuntimeStatusProjection(null, listOf(lena), closed = false, revision = "1")))
		}
	private val model by lazy {
		val who = Forgotten("https://bittery.brandt.example", "lena@brandt.example", allowsPlainHttp = false, sendsMail = true)
		RecoverViewModel(core, who, CoroutineScope(Dispatchers.Main), onLeave = {}) { done = it }
	}

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun toThePassword() {
		model.sendCode()
		model.code.setTextAndPlaceCursorAtEnd("123456")
		model.checkCode()
		model.recoveryKey.text.setTextAndPlaceCursorAtEnd(RECOVERY_KEY)
		model.takeKey()
		assertEquals(RecoverStep.Password, model.steps.last())
		for (field in listOf(model.password.text, model.again)) field.setTextAndPlaceCursorAtEnd("ein ganz neuer Satz")
	}

	@Test
	fun `whoever has their kit gets a new password and a new kit`() {
		toThePassword()
		model.recover()
		val kit = model.recovered?.kit
		assertEquals(NEW_SECRET_KEY, kit?.secretKey)
		assertEquals(RECOVERY_KEY, kit?.recoveryKey)
		assertEquals(WHOLE_ADDRESS, kit?.serverUrl)
		model.back()
		assertEquals("nobody leaves the new kit by accident", listOf(RecoverStep.Kit), model.steps.toList())
		model.noteSaved(true)
		model.lastCharacters.setTextAndPlaceCursorAtEnd("ABCDE")
		model.check()
		assertEquals(R.string.kit_check_wrong, model.problem)
		assertNull(done)
		model.lastCharacters.setTextAndPlaceCursorAtEnd("WXYZ2")
		model.check()
		assertEquals(lena.accountId, done)
	}

	@Test
	fun `a slip in the new password is found before anything is sent`() {
		toThePassword()
		model.again.setTextAndPlaceCursorAtEnd("ein ganz neuer Staz")
		model.recover()
		assertEquals(true, model.isNotTheSame)
		assertEquals(RecoverStep.Password, model.steps.last())
	}

	@Test
	fun `each way it can fail leads to where somebody can go on`() {
		fun failed(code: RuntimeErrorCode) = RuntimeOutcome.Failed(RuntimeError(code, ""))
		toThePassword()
		answer = failed(RuntimeErrorCode.ConnectionRequired)
		model.recover()
		assertEquals(R.string.recover_password_no_connection, model.problem)
		answer = RuntimeOutcome.Succeeded(RuntimeResponse.RecoveryKeyRejected)
		model.recover()
		assertEquals(R.string.recover_key_rejected, model.recoveryKey.problem)
		assertEquals(RecoverStep.RecoveryKey, model.steps.last())
		for ((code, why) in listOf(RuntimeErrorCode.OutcomeUnknown to NotRecovered.Unknown, RuntimeErrorCode.AuthorityMissing to NotRecovered.NotChanged)) {
			model.takeKey()
			answer = failed(code)
			model.recover()
			assertEquals(why, model.ended)
			assertEquals(listOf(RecoverStep.Email), model.steps.toList())
			assertEquals("", model.recoveryKey.text.text.toString())
			toThePassword()
			model.back()
		}
	}
}
