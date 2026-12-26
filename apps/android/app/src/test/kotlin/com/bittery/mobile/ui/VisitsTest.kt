package com.bittery.mobile.ui

import com.bittery.mobile.platform.Visits
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class VisitsTest {
	private val steps = mutableListOf<String>()

	private fun TestScope.visits() = Visits(backgroundScope)

	@Test
	fun `whoever comes back at once sees nothing before Core knows that they had left`() = runTest {
		val visits = visits()
		visits.come { steps += "look" }
		runCurrent()
		assertFalse(visits.isCovered.value)

		val draft = CompletableDeferred<Unit>()
		visits.leave {
			draft.await()
			steps += "left"
		}
		visits.come { steps += "look again" }
		backgroundScope.launch { visits.inTurn { steps += "fill" } }
		runCurrent()
		assertTrue(visits.isCovered.value)
		assertEquals(listOf("look"), steps)

		draft.complete(Unit)
		runCurrent()
		assertEquals(listOf("look", "left", "look again", "fill"), steps)
		assertFalse(visits.isCovered.value)
	}

	@Test
	fun `a look that ends after somebody has left again shows nothing`() = runTest {
		val visits = visits()
		val look = CompletableDeferred<Unit>()
		visits.come { look.await() }
		visits.leave {}
		val next = CompletableDeferred<Unit>()
		visits.come { next.await() }
		look.complete(Unit)
		runCurrent()
		assertTrue(visits.isCovered.value)
		next.complete(Unit)
		runCurrent()
		assertFalse(visits.isCovered.value)
	}
}
