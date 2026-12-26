package com.bittery.mobile.autofill

import com.bittery.mobile.autofill.AskedField.Kind
import com.bittery.mobile.autofill.FieldUse.NewPassword
import com.bittery.mobile.autofill.FieldUse.NewUserName
import com.bittery.mobile.autofill.FieldUse.Password
import com.bittery.mobile.autofill.FieldUse.UserName
import java.io.File
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

class FieldUseTest {
	@Serializable
	private class Page(val page: String, val words: String, val fields: List<Named>)

	@Serializable
	private class Named(val words: String, val type: String = "text", val autocomplete: String = "", val maxLength: Int = 0, val use: String?)

	/** The rules of the Extension are written a second time here, so both read the same pages. */
	@Test
	fun `every page is read as in the Extension`() {
		val pages = Json.decodeFromString<List<Page>>(File("../../extension/tests/lib/login-fields.json").readText())
		for (page in pages) {
			val fields =
				page.fields.map { AskedField(it.words, Kind.valueOf(it.type.replaceFirstChar(Char::uppercase)), listOf(it.autocomplete).filter(String::isNotEmpty), it.maxLength) }
			// Nothing is filled in there.
			val uses = usesOf(fields, page.words).map { it.takeIf { it != NewUserName } }
			assertEquals(page.page, page.fields.map { it.use }, uses.map { it?.name?.replaceFirstChar(Char::lowercase) })
		}
	}

	private fun text(words: String, vararg named: String) = AskedField(words, Kind.Text, named.toList())

	private fun email(words: String) = AskedField(words, Kind.Email)

	private fun password(words: String, vararg named: String) = AskedField(words, Kind.Password, named.toList())

	private fun check(page: String, words: String, vararg fields: Pair<AskedField, FieldUse?>) =
		assertEquals(page, fields.map { it.second }, usesOf(fields.map { it.first }, words))

	@Test
	fun `an app names its fields with the hints of Android`() =
		check("", "", text("edit_1", "username") to UserName, password("edit_2", "password") to Password)

	@Test
	fun `a browser can name the password first`() {
		check("Firefox", "Anmelden", password("password pass Passwort", "current-password") to Password, text("username user Benutzername", "username") to UserName)
		check("without names", "Anmelden", password("p Passwort") to Password, text("k Kundennummer") to UserName)
		check("an address", "Anmelden", password("p Passwort") to Password, email("mail") to UserName)
		check("a newsletter", "Anmelden", password("p Passwort") to Password, email("newsletter") to null)
		check("more of the page", "Anmelden", password("p Passwort") to Password, email("mail") to null, text("Nachricht") to null)
	}

	@Test
	fun `the name of a new Account belongs to what is saved`() {
		check("sign up", "Registrieren", text("r1 Benutzername") to NewUserName, email("r2") to null, password("r3 Passwort") to NewPassword, password("r4 wiederholen") to NewPassword)
		check("with a person", "Weiter", text("firstname") to null, text("lastname") to null, email("mail") to NewUserName, password("password") to NewPassword)
	}
}
