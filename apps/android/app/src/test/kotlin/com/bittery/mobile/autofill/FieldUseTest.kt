package com.bittery.mobile.autofill

import com.bittery.mobile.autofill.AskedField.Kind
import com.bittery.mobile.autofill.FieldUse.Code
import com.bittery.mobile.autofill.FieldUse.NewPassword
import com.bittery.mobile.autofill.FieldUse.NewUserName
import com.bittery.mobile.autofill.FieldUse.Password
import com.bittery.mobile.autofill.FieldUse.UserName
import org.junit.Assert.assertEquals
import org.junit.Test

/** The pages are those of the Extension, in `tests/lib/forms`, as far as a Login has something for them. */
class FieldUseTest {
	private fun text(words: String, vararg named: String) = AskedField(words, Kind.Text, named.toList())

	private fun email(words: String) = AskedField(words, Kind.Email)

	private fun password(words: String, vararg named: String) = AskedField(words, Kind.Password, named.toList())

	private fun check(page: String, words: String, vararg fields: Pair<AskedField, FieldUse?>) =
		assertEquals(page, fields.map { it.second }, usesOf(fields.map { it.first }, words))

	@Test
	fun `a sign-in gets the user name and the password`() {
		check("wordpress", "Log In", text("log user_login Username or Email Address") to UserName, password("pwd user_pass Password") to Password)
		check("shopify", "Sign in", email("customer[email]") to UserName, password("customer[password]") to Password)
		check("without words", "", text("i1") to UserName, password("i2") to Password)
		check("bank", "Anmelden", text("b1 Kontonummer") to UserName, password("b2 PIN") to Password)
		check("phone", "", AskedField("phone Telefon") to UserName, password("pass") to Password)
		check("search beside it", "Anmelden", text("Suche") to null, AskedField("q", Kind.Search) to null, text("user") to UserName, password("pass") to Password)
		check("trap", "Login", text("website leave this empty") to null, text("login") to UserName, password("secret") to Password)
		check("an app with hints", "", text("edit_1", "username") to UserName, password("edit_2", "password") to Password)
		check("with a code", "Login", text("u user") to UserName, password("p") to Password, text("t Einmalcode") to Code)
	}

	@Test
	fun `a browser can name the password first`() {
		check("Firefox", "Anmelden", password("password pass Passwort", "current-password") to Password, text("username user Benutzername", "username") to UserName)
		check("without names", "Anmelden", password("p Passwort") to Password, text("k Kundennummer") to UserName)
		check("an address", "Anmelden", password("p Passwort") to Password, email("mail") to UserName)
		check("a newsletter", "Anmelden", password("p Passwort") to Password, email("newsletter") to null)
		check("more of the page", "Anmelden", password("p Passwort") to Password, email("mail") to null, text("Nachricht") to null)
	}

	@Test
	fun `a sign-in over several pages`() {
		check("user name", "Weiter", email("identifier E-Mail oder Telefonnummer") to UserName)
		check("named", "", text("i0116", "username") to UserName)
		check("password", "Weiter", password("Passwd") to Password)
		check("code", "", text("totpPin Enter code") to Code)
		check("code by SMS", "", text("feld7", "one-time-code") to Code)
		check("six fields", "", *(1..6).map { AskedField("d$it", maxLength = 1) to Code }.toTypedArray())
	}

	@Test
	fun `a new password is never the one that exists`() {
		check("sign up", "Registrieren", text("r1 Benutzername") to NewUserName, email("r2") to null, password("r3 Passwort") to NewPassword, password("r4 wiederholen") to NewPassword)
		check("with a person", "Weiter", text("firstname") to null, text("lastname") to null, email("mail") to NewUserName, password("password") to NewPassword)
		check("change", "Save", password("old password") to Password, password("new password") to NewPassword, password("confirm password") to NewPassword)
		check("change without words", "", password("x1") to Password, password("x2") to NewPassword, password("x3") to NewPassword)
		check("reset", "", password("pass1 New password", "new-password") to NewPassword)
	}

	@Test
	fun `a page that asks for no login gets none`() {
		check("newsletter", "Newsletter abonnieren", email("nl-email") to null)
		check("contact", "Senden", text("Name") to null, email("mail") to null, text("Nachricht") to null)
		check("search", "Suchen", text("Suchbegriff") to null)
		check("one address alone", "", email("mail") to null)
		check("card", "Bezahlen", text("Kartennummer", "cc-number") to null, password("cvv") to null)
	}
}
