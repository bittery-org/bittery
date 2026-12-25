package com.bittery.mobile.ui.kit

import android.content.ContentResolver
import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.pdf.PdfDocument
import android.graphics.text.LineBreaker
import android.net.Uri
import android.provider.DocumentsContract
import android.text.StaticLayout
import android.text.TextPaint
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.ui.geometry.Size
import androidx.core.content.res.ResourcesCompat
import androidx.core.graphics.withTranslation
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.EmergencyKit
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.root.Root
import com.bittery.mobile.ui.text
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.WriterException
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.withContext

/** In points. What is printed fits on A4 and on Letter, whichever paper lies in the printer. */
private val A4 = 595 to 842
private val LETTER = 612 to 792
private val PRINTS_ON_LETTER = setOf("US", "CA", "MX", "PH", "CL", "CO", "VE")
private const val SIDE = 64f
private const val TOP = 64f

/** The code on the sheet, about four centimetres wide. */
private const val CODE = 116f

private const val FINE = 8
private val GRAY = 0xFF525252.toInt()
private val FRAME = 0xFF8C8C8C.toInt()

/** The text of the code on the sheet. Without it the sheet still has both keys. */
suspend fun CoreClient.codeOf(kit: EmergencyKit): String? =
	((request(RuntimeRequest.WriteEmergencyKit(kit)) as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.EmergencyKitWritten)?.text

/** Writes the sheet to where the person wants it. Answers whether they have it now. */
suspend fun ContentResolver.saveKit(place: Uri, kit: EmergencyKit, name: String, code: String?, words: Resources): Boolean =
	withContext(Dispatchers.IO) {
		try {
			val sheet = printKit(kit, name, code, words)
			checkNotNull(openOutputStream(place, "wt")).use { it.write(sheet) }
			true
		} catch (_: Exception) {
			// Whatever went wrong, half a sheet is worse than none.
			try {
				DocumentsContract.deleteDocument(this@saveKit, place)
			} catch (_: Exception) {
				// Not every place can delete.
			}
			false
		}
	}

/** The address as somebody types it: without `https://`, and with its secret part. */
private fun addressOnKit(serverUrl: String) = serverUrl.removePrefix("https://").removeSuffix("/")

/** One page. [code] stands on it for a camera, and once more behind the file, where Bittery finds it without one. */
fun printKit(kit: EmergencyKit, name: String, code: String?, words: Resources): ByteArray {
	val document = PdfDocument()
	try {
		val locale = words.configuration.locales[0]
		val (width, height) = if (locale.country in PRINTS_ON_LETTER) LETTER else A4
		val page = document.startPage(PdfDocument.PageInfo.Builder(width, height, 1).create())
		Sheet(page.canvas, width - 2 * SIDE).draw(kit, name, code?.let(::cellsOf), LocalDate.now().format(DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(locale)), words)
		document.finishPage(page)
		val file = ByteArrayOutputStream()
		document.writeTo(file)
		return if (code == null) file.toByteArray() else withKeywords(file.toByteArray(), code)
	} catch (failure: IOException) {
		throw IllegalStateException("The sheet could not be written.", failure)
	} finally {
		document.close()
	}
}

/**
 * Bittery in a browser looks for the code among the keywords of the file. Android cannot write any, so they
 * come as an update behind the end, as the format allows it. A file that is built in another way stays as it is.
 */
fun withKeywords(pdf: ByteArray, keywords: String): ByteArray {
	val end = pdf.toString(Charsets.ISO_8859_1).substringAfterLast("trailer", "")
	val size = Regex("/Size (\\d+)").find(end)?.groupValues?.get(1)?.toInt() ?: return pdf
	val root = Regex("/Root (\\d+ \\d+ R)").find(end)?.groupValues?.get(1) ?: return pdf
	val before = Regex("startxref\\s+(\\d+)").find(end)?.groupValues?.get(1) ?: return pdf
	val entry = "\n$size 0 obj\n<</Keywords ($keywords)>>\nendobj\n"
	val table = pdf.size + entry.length
	val place = (pdf.size + 1).toString().padStart(10, '0')
	return pdf + "${entry}xref\n$size 1\n$place 00000 n \ntrailer\n<</Size ${size + 1} /Root $root /Info $size 0 R /Prev $before>>\nstartxref\n$table\n%%EOF\n".toByteArray(Charsets.ISO_8859_1)
}

/** Dark and light, row by row. `M`: a fold or a spot on the paper does no harm. */
private fun cellsOf(code: String): List<List<Boolean>>? =
	try {
		val hints = mapOf(EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.M, EncodeHintType.MARGIN to 0)
		val matrix = QRCodeWriter().encode(code, BarcodeFormat.QR_CODE, 0, 0, hints)
		List(matrix.height) { y -> List(matrix.width) { x -> matrix[x, y] } }
	} catch (_: WriterException) {
		// Without the code the sheet is still worth printing.
		null
	}

private class Sheet(private val canvas: Canvas, private val width: Float) {
	private var y = TOP

	private fun write(text: String, size: Float, color: Int = Color.BLACK, face: Typeface = Typeface.SANS_SERIF, x: Float = SIDE, room: Float = width) {
		val paint =
			TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
				textSize = size
				this.color = color
				typeface = face
			}
		val layout = StaticLayout.Builder.obtain(text, 0, text.length, paint, room.roundToInt()).setLineSpacing(0f, 1.18f).setBreakStrategy(LineBreaker.BREAK_STRATEGY_SIMPLE).build()
		canvas.withTranslation(x, y) { layout.draw(this) }
		y += layout.height
	}

	fun draw(kit: EmergencyKit, name: String, code: List<List<Boolean>>?, date: String, words: Resources) {
		val bold = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
		// Drawn large and made small, because a picture of its own size would be coarse on paper.
		val logo = checkNotNull(ResourcesCompat.getDrawable(words, R.drawable.logo_sign, null)).mutate()
		logo.setTint(Color.BLACK)
		logo.setBounds(0, 0, 34 * FINE * logo.intrinsicWidth / logo.intrinsicHeight, 34 * FINE)
		canvas.withTranslation(SIDE, y) {
			scale(1f / FINE, 1f / FINE)
			logo.draw(this)
		}
		y += 4
		write(words.getString(R.string.kit), 22f, face = bold, x = SIDE + 36)
		y += 18
		for (line in listOf(name.ifEmpty { kit.email }, addressOnKit(kit.serverUrl), words.getString(R.string.kit_file_made, date))) write(line, 11f, GRAY)
		y += 20
		val keys =
			listOf(
				Triple(kit.secretKey, R.string.kit_secret_key, R.string.kit_file_secret_key),
				Triple(kit.recoveryKey, R.string.kit_recovery_key, R.string.kit_file_recovery_key),
			)
		for ((key, label, use) in keys) if (key != null) framed {
			write(words.getString(label), 12f, face = bold, x = SIDE + 18)
			y += 4
			write(linesOf(key), 17f, face = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD), x = SIDE + 18, room = width - 36)
			y += 3
			write(words.getString(use), 10f, GRAY, x = SIDE + 18, room = width - 36)
		}
		write(words.getString(R.string.kit_file_password), 12f, face = bold)
		write(words.getString(R.string.kit_file_password_use), 10f, GRAY)
		y += 30
		canvas.drawLine(SIDE, y, SIDE + width, y, Paint().apply { color = GRAY; strokeWidth = 0.8f })
		y += 24
		if (code != null) draw(code)
		val advice = listOfNotNull(R.string.kit_file_keep, R.string.kit_file_danger, R.string.kit_file_lost, R.string.kit_file_code.takeIf { code != null })
		for (line in advice) {
			write(words.getString(line), 10.5f, room = if (code == null) width else width - CODE - 28)
			y += 7
		}
	}

	private fun framed(content: () -> Unit) {
		val top = y
		y += 14
		content()
		y += 14
		val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; color = FRAME; strokeWidth = 1f }
		canvas.drawRoundRect(SIDE, top, SIDE + width, y, 12f, 12f, line)
		y += 16
	}

	/** Only between two groups, and the hyphen stays at the end of the line. */
	private fun linesOf(key: String): String {
		val perLine = ((width - 36) / (17f * 0.6f)).toInt()
		val lines = mutableListOf("")
		for (group in key.split(Regex("(?<=-)"))) if (lines.last().length + group.length <= perLine) lines[lines.lastIndex] += group else lines += group
		return lines.joinToString("\n")
	}

	/** In the lower right corner of what is printed, where nothing is written by hand. */
	private fun draw(cells: List<List<Boolean>>) {
		val size = CODE / cells.size
		val black = Paint()
		cells.forEachIndexed { row, line ->
			line.forEachIndexed { column, isDark ->
				// They overlap a little, so that no printer leaves a white line between them.
				if (isDark) canvas.drawRect(SIDE + width - CODE + column * size, y + row * size, SIDE + width - CODE + (column + 1) * size + 0.05f, y + (row + 1) * size + 0.05f, black)
			}
		}
	}
}
