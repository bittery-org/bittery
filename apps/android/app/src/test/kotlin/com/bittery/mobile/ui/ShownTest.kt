package com.bittery.mobile.ui

import com.bittery.mobile.ui.items.Shown
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ShownTest {
	@Test
	fun `whoever looks at one secret sees no other`() {
		val shown = Shown()
		shown.toggle("number")
		assertTrue("number" in shown)
		assertFalse("pin" in shown)
		shown.toggle("pin")
		shown.toggle("number")
		assertFalse("number" in shown)
		assertTrue("pin" in shown)
	}
}
