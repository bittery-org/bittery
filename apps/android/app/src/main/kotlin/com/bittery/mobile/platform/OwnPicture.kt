package com.bittery.mobile.platform

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.util.Base64
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlin.math.max
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Larger than any place that shows it, and small enough for every Server. */
private const val LONGEST_SIDE = 512
private const val QUALITY = 88

/** A picture that somebody chose for a Vault, ready to be sent. */
class OwnPicture(val bitmap: Bitmap, private val bytes: ByteArray) {
	/** As Core takes it. */
	fun asText(): String = Base64.encodeToString(bytes, Base64.NO_WRAP)
}

/**
 * Reads the chosen picture and draws it anew in a small size. A photo of a phone is too large for the Server,
 * and it says where it was taken. `null` when it is no picture.
 */
suspend fun ContentResolver.ownPicture(uri: Uri): OwnPicture? = withContext(Dispatchers.IO) {
	try {
		val bitmap =
			ImageDecoder.decodeBitmap(ImageDecoder.createSource(this@ownPicture, uri)) { decoder, info, _ ->
				decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
				val longest = max(info.size.width, info.size.height)
				if (longest > LONGEST_SIDE) decoder.setTargetSize((info.size.width * LONGEST_SIDE / longest).coerceAtLeast(1), (info.size.height * LONGEST_SIDE / longest).coerceAtLeast(1))
			}
		val bytes = ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.WEBP_LOSSY, QUALITY, it) }.toByteArray()
		OwnPicture(bitmap, bytes)
	} catch (_: IOException) {
		null
	} catch (_: SecurityException) {
		null
	}
}
