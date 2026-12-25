package com.bittery.mobile.ui

import com.bittery.mobile.ui.items.hostIn
import com.bittery.mobile.ui.items.longDate
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class ItemValuesTest {
	/** The rest of it can be a secret, and the Server hears nothing of that. The same table is in the tests for iOS. */
	@Test
	fun `only the name of a website is asked for its picture`() {
		val hosts =
			mapOf(
				"shop.example" to "shop.example",
				" https://www.shop.example/login " to "www.shop.example",
				"https://intern.kunde.example/reset?token=abc.def" to "intern.kunde.example",
				"shop.example?token=abc.def" to "shop.example",
				"shop.example#abc.def" to "shop.example",
				"https://lena:secret@shop.example/" to "shop.example",
				"lena@shop.example" to "shop.example",
				"http://nas.home:5001/photos" to "nas.home",
				"netflix" to null,
				"https://" to null,
				"two words.example" to null,
				"" to null,
			)
		for ((website, host) in hosts) assertEquals(website, host, hostIn(website))
	}

	/** Another client or an import has written it. */
	@Test
	fun `a moment that is none stays as it was written`() {
		assertEquals("October 12, 2026", longDate("2026-10-12T10:00:00Z", Locale.US))
		for (odd in listOf("", "last spring", "2026-13-45T10:00:00Z", "2026-10-12")) assertEquals(odd, longDate(odd, Locale.US))
	}
}
