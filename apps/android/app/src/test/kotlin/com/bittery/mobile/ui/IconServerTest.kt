package com.bittery.mobile.ui

import com.bittery.mobile.core.FakeCore
import com.bittery.mobile.platform.iconServer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class IconServerTest {
	@Test
	fun `whoever turned the icons off has no Server to ask for one`() {
		assertEquals("https://bittery.brandt.example", FakeCore.lena.iconServer)
		assertNull(FakeCore.lena.copy(hidesWebsiteIcons = true).iconServer)
	}
}
