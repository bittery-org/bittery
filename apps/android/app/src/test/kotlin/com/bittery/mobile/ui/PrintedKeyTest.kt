package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.ui.text.TextRange
import com.bittery.mobile.ui.kit.GroupedKey
import com.bittery.mobile.ui.kit.PrintedKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PrintedKeyTest {
	private val whole = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"

	@Test
	fun `a key groups itself however it is typed`() {
		assertEquals(whole, PrintedKey.Secret.grouped(" a3 abcdefghijkl mnopqrstuvwxyz2 "))
		assertEquals(whole, PrintedKey.Secret.grouped("ABCDEFGHIJKLMNOPQRSTUVWXYZ2"))
		assertEquals("A", PrintedKey.Secret.grouped("a"))
		assertEquals(0, PrintedKey.Secret.missing(whole))
	}

	@Test
	fun `the other key of the kit stays what it is`() {
		assertEquals("R1-ABC", PrintedKey.Secret.grouped("r1-abc"))
	}

	@Test
	fun `a sign that is never printed is a typing error`() {
		assertTrue(PrintedKey.Secret.hasOnlyItsSigns(whole))
		assertFalse(PrintedKey.Secret.hasOnlyItsSigns(whole.replace('B', '8')))
	}

	@Test
	fun `the caret stays behind the same sign`() {
		val state = TextFieldState("A3-ABCDEF-GH", TextRange(6))
		state.edit { with(GroupedKey(PrintedKey.Secret)) { replace(6, 6, "x").also { transformInput() } } }
		assertEquals("A3-ABCXDE-FGH", state.text.toString())
		assertEquals(TextRange(7), state.selection)
	}
}
