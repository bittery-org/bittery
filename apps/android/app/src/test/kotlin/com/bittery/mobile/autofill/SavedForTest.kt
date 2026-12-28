package com.bittery.mobile.autofill

import com.bittery.mobile.core.protocol.LoginForPage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SavedForTest {
	private fun login(address: String, isExact: Boolean, userName: String = "lena") =
		LoginForPage("lena", address, canAddAddress = true, isExact = isExact, itemId = "shop", losesEncryption = false, otherPeople = 0, title = "Shop", userName = userName, vaultId = "home", vaultName = "Home")

	@Test
	fun `a suggestion says for which host it was saved unless that is the page itself`() {
		assertEquals("konto.shop.example · lena", login("https://konto.shop.example/login", isExact = false).note)
		assertEquals("shop.example:8443 · Home", login("shop.example:8443", isExact = false, userName = "").note)
		assertEquals("lena", login("https://shop.example", isExact = true).note)
		assertNull(login("https://shop.example", isExact = true).savedFor)
		assertNull(login("", isExact = false).savedFor)
	}
}
