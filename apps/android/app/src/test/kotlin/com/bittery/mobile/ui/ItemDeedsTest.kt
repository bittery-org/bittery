package com.bittery.mobile.ui

import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.items.ItemDeeds
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ItemDeedsTest {
	private class SlowCore : CoreClient {
		var answer = CompletableDeferred<Unit>()
		var answers: RuntimeResponse = RuntimeResponse.Accepted(itemId = "bank", operationId = "one", replicaRevision = "2")
		val requests = mutableListOf<RuntimeRequest>()

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			requests += request
			answer.await()
			return RuntimeOutcome.Succeeded(answers)
		}
	}

	@Test
	fun `no Item is named once its Account has locked, whenever the answer comes`() =
		runTest(UnconfinedTestDispatcher()) {
			val core = SlowCore()
			val messages = Messages().apply { open = setOf("lena", "jonas") }
			val deeds = ItemDeeds(core, backgroundScope, messages, PlainWords)
			deeds.trash("lena", bank)
			// Jonas is still open, and what is about Lena has no place there.
			messages.open = setOf("jonas")
			core.answer.complete(Unit)
			assertNull(messages.shown)

			messages.open = setOf("lena", "jonas")
			deeds.trash("lena", bank)
			assertNotNull(messages.shown?.action)
			messages.open = setOf("jonas")
			assertNull(messages.shown)
		}

	@Test
	fun `everything that the Server has lost goes back in one step, and says what needs an answer first`() =
		runTest(UnconfinedTestDispatcher()) {
			val core = SlowCore()
			val messages = Messages().apply { open = setOf("lena") }
			val deeds = ItemDeeds(core, backgroundScope, messages, PlainWords)
			val left = mutableListOf<Boolean>()
			deeds.saveNewer("lena") { left += it }
			deeds.saveNewer("lena") { left += it }
			assertTrue(deeds.isBusy("lena"))
			core.answers = RuntimeResponse.NewerItemsSaved(left = 2, saved = 40)
			core.answer.complete(Unit)
			assertEquals(listOf(true), left)
			assertEquals(PlainWords.get(R.string.newer_toast_saved_plural, 40), messages.shown?.text)

			core.answers = RuntimeResponse.NewerItemsSaved(left = 0, saved = 2)
			deeds.saveNewer("lena", "familie") { left += it }
			assertEquals(listOf(true, false), left)
			assertEquals(listOf(null, "familie"), core.requests.map { (it as RuntimeRequest.SaveNewerItems).vaultId })
			assertFalse(deeds.isBusy("lena"))
		}

	private val bank = ListedItem(itemId = "bank", vaultId = "familie", title = "Bank", category = ItemCategory.Login, favorite = false, status = ItemProjectionStatus.Authoritative, steps = emptyList())
}
