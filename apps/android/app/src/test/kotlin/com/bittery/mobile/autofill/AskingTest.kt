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
}
