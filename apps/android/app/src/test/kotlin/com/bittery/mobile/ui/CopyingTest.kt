package com.bittery.mobile.ui

import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.platform.Clipboard
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.ui.items.Copying
import com.bittery.mobile.ui.items.NextStep
import com.bittery.mobile.ui.items.daysLeft
import java.time.OffsetDateTime
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class CopyingTest {
	private class Values(var problem: RuntimeErrorCode? = null) : CoreClient {
		val used = mutableListOf<String>()

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			problem?.let { return RuntimeOutcome.Failed(RuntimeError(it, "")) }
			val answer =
				when (request) {
					is RuntimeRequest.ReadItemValue -> RuntimeResponse.ItemValueRead("value of ${request.step}")
					is RuntimeRequest.ItemTotp -> RuntimeResponse.ItemTotp("153542")
					is RuntimeRequest.NoteItemUsed -> RuntimeResponse.Noted.also { used += request.itemId }
					else -> error("not asked here: $request")
				}
			return RuntimeOutcome.Succeeded(answer)
		}

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
	}

	private class Paper : Clipboard {
		override val copied = MutableStateFlow<Copied?>(null)
		val copies = mutableListOf<Pair<String, Boolean>>()

		override fun copy(place: String, text: String, isSecret: Boolean) {
			copies += text to isSecret
		}
	}

	private val github =
		ListedItem(
			category = ItemCategory.Login,
			favorite = false,
			itemId = "github",
			status = ItemProjectionStatus.Authoritative,
			steps = listOf(ItemStep.Username, ItemStep.Password, ItemStep.Code),
			title = "GitHub",
			vaultId = "privat",
		)

	@Test
	fun `each step leads to the next one, and only secrets are taken away again`() =
		runTest(UnconfinedTestDispatcher()) {
			val (core, paper) = Values() to Paper()
			val copying = Copying(core, paper, backgroundScope)
			copying.copyStep("lena", github, ItemStep.Username)
			assertEquals(NextStep("github", ItemStep.Password), copying.next.value)
			copying.copyStep("lena", github, ItemStep.Password)
			assertEquals(NextStep("github", ItemStep.Code), copying.next.value)
			copying.copyStep("lena", github, ItemStep.Code)
			assertNull(copying.next.value)
			assertEquals(listOf("value of Username" to false, "value of Password" to true, "153542" to true), paper.copies)
			assertEquals(List(3) { "github" }, core.used)
		}

	@Test
	fun `nobody is led on for long, and what Core refuses is not copied`() =
		runTest(UnconfinedTestDispatcher()) {
			val (core, paper) = Values() to Paper()
			val copying = Copying(core, paper, backgroundScope)
			copying.copyStep("lena", github, ItemStep.Username)
			advanceTimeBy(180_001)
			assertNull(copying.next.value)
			core.problem = RuntimeErrorCode.AuthenticationRequired
			assertEquals(RuntimeErrorCode.AuthenticationRequired, copying.copyStep("lena", github, ItemStep.Password))
			assertEquals(1, paper.copies.size)
		}

	@Test
	fun `the Trash keeps an Item for ninety days`() {
		val now = OffsetDateTime.parse("2026-12-24T10:00:00Z")
		assertEquals(90, daysLeft("2026-12-24T10:00:00Z", now))
		assertEquals(1, daysLeft("2026-09-25T11:00:00Z", now))
		assertEquals(0, daysLeft("2026-09-01T10:00:00Z", now))
	}
}
