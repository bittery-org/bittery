package com.bittery.mobile.ui

import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.items.TrashViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TrashViewModelTest {
	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	@Test
	fun `one that cannot be deleted keeps none of the others`() {
		val asked = mutableListOf<String>()
		val core =
			object : CoreClient {
				override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()

				override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
					val itemId = (request as RuntimeRequest.PermanentlyDeleteItem).also { assertEquals("lena", it.accountId) }.itemId
					asked += itemId
					return if (itemId == "bank") RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.AccessDenied, "")) else RuntimeOutcome.Succeeded(RuntimeResponse.Accepted(itemId, "operation", "2"))
				}
			}
		val problems = mutableListOf<RuntimeErrorCode?>()
		TrashViewModel(core, "lena").deleteForGood(listOf("post", "bank", "bahn").map(::item)) { problems += it }
		assertEquals(listOf("post", "bank", "bahn"), asked)
		assertEquals(listOf<RuntimeErrorCode?>(RuntimeErrorCode.AccessDenied), problems)
	}

	private fun item(id: String) = ListedItem(itemId = id, vaultId = "familie", title = id, category = ItemCategory.Login, favorite = false, status = ItemProjectionStatus.Authoritative, steps = emptyList())
}
