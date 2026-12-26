package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.account.DeleteViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DeleteViewModelTest {
	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun problemAfter(code: RuntimeErrorCode): Int? {
		val core =
			object : CoreClient {
				override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()

				override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
					assertEquals(RuntimeRequest.DeleteAccount(accountId = "lena", confirmEmail = "lena@brandt.example", masterPassword = "correct horse"), request)
					return RuntimeOutcome.Failed(RuntimeError(code, ""))
				}
			}
		return DeleteViewModel(core, "lena", "lena@brandt.example").run {
			masterPassword.setTextAndPlaceCursorAtEnd("correct horse")
			delete()
			problem
		}
	}

	@Test
	fun `what lies in the Trash counts too before an Account is deleted`() = runTest {
		val counts = mapOf("privat" to RuntimeResponse.VaultItemsCounted(items = 4, trashed = 2), "kita" to RuntimeResponse.VaultItemsCounted(items = 1, trashed = 0))
		val core =
			object : CoreClient {
				override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()

				override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
					val counted = counts[(request as RuntimeRequest.CountVaultItems).vaultId]
					return counted?.let { RuntimeOutcome.Succeeded(it) } ?: RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.AuthorityMissing, ""))
				}
			}
		val model = DeleteViewModel(core, "lena", "lena@brandt.example")
		assertEquals(7L, model.countIn(listOf("privat", "kita")))
		assertEquals(null, model.countIn(listOf("privat", "gone")))
	}

	@Test
	fun `whoever locks meanwhile reads that the Account may be deleted`() {
		for (code in listOf(RuntimeErrorCode.OutcomeUnknown, RuntimeErrorCode.RuntimeClosed, RuntimeErrorCode.Cancelled, RuntimeErrorCode.InvariantViolation))
			assertEquals("$code", R.string.account_delete_unknown, problemAfter(code))
		assertEquals(R.string.account_not_deleted, problemAfter(RuntimeErrorCode.AuthenticationUnavailable))
		assertEquals(R.string.error_master_password_wrong, problemAfter(RuntimeErrorCode.CredentialsRejected))
	}
}
