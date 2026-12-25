package com.bittery.mobile.autofill

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class OrElseTest {
	private fun deeper(): Int = 1 + deeper()

	@Test
	fun `whatever another app has written, reading it gives nothing at worst`() = runBlocking {
		assertEquals("read", readOr("nothing") { "read" })
		assertEquals("nothing", readOr("nothing") { error("no sense") })
		assertEquals(0, readOr(0, ::deeper))
		assertEquals(0, orElse(0) { deeper() })
	}

	@Test
	fun `somebody who has gone away is no mistake`() {
		assertThrows(CancellationException::class.java) { readOr(0) { throw CancellationException() } }
	}
}
