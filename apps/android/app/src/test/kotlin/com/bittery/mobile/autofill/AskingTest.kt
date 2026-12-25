package com.bittery.mobile.autofill

import com.bittery.mobile.core.protocol.PhoneApp
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val CHROME = "com.android.chrome"
private const val ADDRESS = "https://shop.example"

class AskingTest {
	private val browsers = browsersIn(File("src/main/res/raw/browsers.json").readText())

	private fun asking(packageName: String, certificate: String, address: String? = ADDRESS) = askingOf(PhoneApp(listOf(certificate), packageName), "An app", address, browsers)

	@Test
	fun `only a browser of the list with its own certificate speaks for a website`() {
		val real = browsers.getValue(CHROME).first()
		assertEquals(Asking.Website(ADDRESS), asking(CHROME, real))
		assertTrue("the name alone says nothing", asking(CHROME, "ab".repeat(32)) is Asking.App)
		assertTrue("a certificate alone neither", asking("example.shop.app", real) is Asking.App)
		assertTrue(askingOf(PhoneApp(emptyList(), CHROME), "", ADDRESS, browsers) is Asking.App)
	}

	@Test
	fun `a browser that shows no page is an app like any other`() =
		assertTrue(asking(CHROME, browsers.getValue(CHROME).first(), address = null) is Asking.App)
}
