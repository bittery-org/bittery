package com.bittery.mobile.ui

import com.bittery.mobile.ui.kit.withKeywords
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class KitFileTest {
	private val code = "bittery:emergency-kit?v=1&server=https%3A%2F%2Fbittery.example"

	@Test
	fun `the code stands behind the file, and every place in it is right`() {
		val file = "%PDF-1.4\n1 0 obj\n<</Type /Catalog>>\nendobj\nxref\n0 2\n0000000000 65535 f \n0000000009 00000 n \ntrailer\n<</Size 2\n/Root 1 0 R>>\nstartxref\n43\n%%EOF\n".toByteArray()
		val text = withKeywords(file, code).decodeToString()
		assertTrue(text.startsWith(file.decodeToString()))
		val table = text.substringAfterLast("startxref\n").substringBefore('\n').toInt()
		assertTrue(text.startsWith("xref\n2 1\n", table))
		val entry = text.substring(table).lines()[2].substringBefore(' ').toInt()
		assertTrue(text.startsWith("2 0 obj\n<</Keywords ($code)>>", entry))
		assertEquals("<</Size 3 /Root 1 0 R /Info 2 0 R /Prev 43>>", text.substringAfterLast("trailer\n").substringBefore('\n'))
	}

	@Test
	fun `a file that is built in another way stays as it is`() {
		val file = "%PDF-1.7\nstartxref\n5\n%%EOF".toByteArray()
		assertArrayEquals(file, withKeywords(file, code))
	}
}
