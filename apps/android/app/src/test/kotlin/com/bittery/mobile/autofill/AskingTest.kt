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

	private val chrome = browsers.getValue(CHROME).first()
	private val shop = Screen("example.shop.app", ADDRESS, isOwnAddress = true)

	private fun asking(certificate: String, screen: Screen) = askingOf(PhoneApp(listOf(certificate), screen.packageName), "An app", screen, browsers)

	@Test
	fun `only a browser of the list with its own certificate speaks for a website`() {
		assertEquals(Asking.Website(ADDRESS), asking(chrome, shop.copy(packageName = CHROME)))
		assertEquals("the name alone says nothing", Asking.Page(ADDRESS, CHROME, "An app"), asking("ab".repeat(32), shop.copy(packageName = CHROME)))
		assertTrue("a certificate alone neither", asking(chrome, shop) is Asking.Page)
	}

	@Test
	fun `a page in an app is not the app itself`() {
		assertEquals(Asking.Page(ADDRESS, "example.shop.app", "An app"), asking("ab".repeat(32), shop))
		assertTrue(asking("ab".repeat(32), shop.copy(isOwnAddress = false)) is Asking.Page)
		assertTrue(asking("ab".repeat(32), Screen("example.shop.app", address = null)) is Asking.App)
	}

	@Test
	fun `a browser that does not say whose field it is speaks for nobody, and is no app with logins`() {
		assertTrue("it can stand in a frame of another website", asking(chrome, Screen(CHROME, ADDRESS, isOwnAddress = false)) is Asking.Page)
		assertTrue(asking(chrome, Screen(CHROME, address = null)) is Asking.Page)
	}

	@Test
	fun `a name in other letters is no address, because there is more than one way to write it`() {
		for (name in listOf("fa\u00DF.example", "sh\u043Ep.example", "shop\u200D.example", "\u212Aiosk.example", "shop\u3002example")) {
			assertEquals(name, "", addressOf("https", name))
			assertEquals(Asking.Page(null, CHROME, "An app"), asking(chrome, Screen(CHROME, addressOf("https", name), isOwnAddress = true)))
		}
	}

	@Test
	fun `an address is written so that nobody can take it for another one`() {
		assertEquals("https://shop.example", addressOf("https", "Shop.example"))
		assertEquals("https://xn--shp-ted.example", addressOf("https", "xn--shp-ted.example"))
		assertEquals("http://nas", addressOf(null, "nas"))
		assertEquals("http://[2001:db8::7]", addressOf("http", "[2001:db8::7]"))
		for (scheme in listOf("1x", "file", "javascript")) assertEquals(scheme, "", addressOf(scheme, "shop.example"))
		for (odd in listOf("", "[::::]", "a b", "\u202e:::[x", "x/y", "a..b", "shop.example@evil.example")) assertEquals(odd, "", addressOf("https", odd))
		assertEquals(Asking.Page(null, CHROME, "An app"), asking(chrome, Screen(CHROME, "", isOwnAddress = true)))
	}
}
