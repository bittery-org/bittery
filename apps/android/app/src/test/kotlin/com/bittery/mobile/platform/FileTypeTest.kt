package com.bittery.mobile.platform

import org.junit.Assert.assertEquals
import org.junit.Test

class FileTypeTest {
	@Test
	fun `the name decides what opens a file, and what an app would run or install is nothing special`() {
		assertEquals("application/pdf", typeOf("Contract.PDF"))
		assertEquals("image/jpeg", typeOf("photo.of.me.jpeg"))
		for (name in listOf("photo.png.apk", "page.html", "image.svg", "person.vcf", "pdf", "", "notes."))
			assertEquals(name, ANY_TYPE, typeOf(name))
	}
}
