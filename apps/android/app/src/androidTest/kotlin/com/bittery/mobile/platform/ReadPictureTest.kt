package com.bittery.mobile.platform

import android.graphics.Bitmap
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ReadPictureTest {
	private fun png(width: Int, height: Int): ByteArray {
		val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.RGB_565).apply { eraseColor(Color.RED) }
		return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 0, it) }.toByteArray()
	}

	@Test
	fun aLargePictureIsReadSmall() {
		val bitmap = checkNotNull(readPicture(png(3000, 1500))).bitmap
		assertEquals(256 to 128, bitmap.width to bitmap.height)
		assertEquals(48, checkNotNull(readPicture(png(48, 48))).bitmap.width)
	}

	@Test
	fun whatCannotBeDrawnIsNoPicture() {
		assertNull(readPicture(ByteArray(0)))
		assertNull(readPicture("<html>".toByteArray()))
		assertNull(readPicture(png(9000, 1)))
		assertNull(readPicture(png(64, 64).copyOf(60)))
	}
}
