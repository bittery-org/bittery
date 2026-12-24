package com.bittery.mobile.ui

import com.bittery.mobile.ui.components.PictureLook
import com.bittery.mobile.ui.components.foundIn
import com.bittery.mobile.ui.components.lookOfPixels
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class FoundTextTest {
	@Test
	fun `letters are found without their accents, best at the beginning of a word`() {
		assertEquals(listOf(9..14), foundIn("Meister, Müller", "muller"))
		assertEquals(listOf(8..9), foundIn("Bastler Stadt", "st"))
		assertEquals(emptyList<IntRange>(), foundIn("Straße", " "))
	}

	@Test
	fun `a picture that fills its square is told apart from a mark`() {
		val red = 0xffe01020.toInt()
		val full = lookOfPixels(IntArray(48 * 48) { red }, 64)
		assertEquals(PictureLook.Kind.Own, full?.kind)
		val dot = lookOfPixels(IntArray(48 * 48) { if (it % 48 in 16..31 && it / 48 in 16..31) red else 0 }, 64)
		assertEquals(PictureLook.Kind.Mark, dot?.kind)
		assertNull(lookOfPixels(IntArray(48 * 48), 64))
	}
}
