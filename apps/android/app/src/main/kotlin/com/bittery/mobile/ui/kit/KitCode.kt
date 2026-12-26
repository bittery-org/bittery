package com.bittery.mobile.ui.kit

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import androidx.camera.core.ImageProxy
import androidx.core.graphics.createBitmap
import com.bittery.mobile.platform.readAtMost
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What Core writes begins like this, wherever it stands. */
private val IN_TEXT = Regex("bittery:emergency-kit\\?\\S+")

/** Far more than a kit that was saved as text. */
private const val MAX_TEXT_BYTES = 64 * 1024

/** The long side of A3 in points of the PDF. A kit is a sheet of A4 or Letter. */
private const val LONGEST_PAGE = 1191

/** Points of the PDF to pixels, so that every square of the code is several of them wide. */
private const val PDF_SCALE = 3

/** What the code in this picture of the camera says, if one is in it. The picture is not kept. */
fun codeIn(image: ImageProxy): String? {
	// The first plane is how bright it is. A code needs no colours.
	val plane = image.planes[0]
	val bright = ByteArray(plane.buffer.remaining()).also(plane.buffer::get)
	return codeIn(PlanarYUVLuminanceSource(bright, plane.rowStride, image.height, 0, 0, image.width, image.height, false))
}

/**
 * What the file of a kit says, or `null` if it is none. It is read where it lies: no copy of it stays on
 * this phone. Core decides whether the text is a kit.
 */
suspend fun textInKitFile(files: ContentResolver, file: Uri): String? =
	withContext(Dispatchers.IO) {
		try {
			if (files.getType(file) == "application/pdf") files.openFileDescriptor(file, "r")?.let(::codeOnFirstPage)
			else files.openInputStream(file)?.use { IN_TEXT.find(it.readAtMost(MAX_TEXT_BYTES).decodeToString())?.value }
		} catch (_: Exception) {
			// Whatever is wrong with the file, it is not a kit that Bittery made.
			null
		}
	}

private fun codeOnFirstPage(pdf: ParcelFileDescriptor): String? =
	PdfRenderer(pdf).use { document ->
		document.openPage(0).use { page ->
			// A drawing or a poster is no kit, and its picture would not fit into the memory.
			if (page.width > LONGEST_PAGE || page.height > LONGEST_PAGE) return@use null
			val picture = createBitmap(page.width * PDF_SCALE, page.height * PDF_SCALE)
			try {
				picture.eraseColor(Color.WHITE)
				page.render(picture, null, null, PdfRenderer.Page.RENDER_MODE_FOR_PRINT)
				codeIn(picture)
			} finally {
				// The keys stand on it.
				picture.eraseColor(Color.WHITE)
				picture.recycle()
			}
		}
	}

private fun codeIn(picture: Bitmap): String? {
	val pixels = IntArray(picture.width * picture.height)
	picture.getPixels(pixels, 0, picture.width, 0, 0, picture.width, picture.height)
	return codeIn(RGBLuminanceSource(picture.width, picture.height, pixels))
}

private fun codeIn(source: LuminanceSource): String? =
	try {
		QRCodeReader().decode(BinaryBitmap(HybridBinarizer(source)), mapOf(DecodeHintType.TRY_HARDER to true)).text
	} catch (_: ReaderException) {
		null
	}
