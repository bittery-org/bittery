package com.bittery.mobile.platform

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.activity.result.contract.ActivityResultContract
import com.bittery.mobile.core.protocol.AttachmentProjection
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.ui.items.entry.NewFile
import java.io.IOException
import java.text.NumberFormat
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext

const val ANY_TYPE = "application/octet-stream"

/**
 * What people look at in another app. Nothing that such an app would run, install or take in, like a page, an app or a
 * contact.
 */
private val TYPES =
	mapOf(
		"png" to "image/png",
		"jpg" to "image/jpeg",
		"jpeg" to "image/jpeg",
		"gif" to "image/gif",
		"webp" to "image/webp",
		"heic" to "image/heic",
		"heif" to "image/heif",
		"pdf" to "application/pdf",
		"txt" to "text/plain",
		"csv" to "text/csv",
		"docx" to "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
		"xlsx" to "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
		"pptx" to "application/vnd.openxmlformats-officedocument.presentationml.presentation",
		"odt" to "application/vnd.oasis.opendocument.text",
		"ods" to "application/vnd.oasis.opendocument.spreadsheet",
	)

/** By the name, which a person sees. The type that comes with a file is the word of whoever uploaded it. */
fun typeOf(name: String) = TYPES[name.substringAfterLast('.', "").lowercase()] ?: ANY_TYPE

/** Asks the person where the opened file goes. It lies nowhere else before. */
object SaveWhere : ActivityResultContract<AttachmentProjection, Uri?>() {
	override fun createIntent(context: Context, input: AttachmentProjection) =
		Intent(Intent.ACTION_CREATE_DOCUMENT)
			.addCategory(Intent.CATEGORY_OPENABLE)
			.setType(typeOf(input.name))
			.putExtra(Intent.EXTRA_TITLE, input.name)

	override fun parseResult(resultCode: Int, intent: Intent?) = intent?.data
}

/** What somebody chose in the picker of the system. `null` when it cannot be read. */
suspend fun ContentResolver.chosen(uri: Uri): NewFile? = withContext(Dispatchers.IO) {
	try {
		val name =
			query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
		// Core has to know how long it is, and what a provider says about that may be an estimate.
		val size = openFileDescriptor(uri, "r")?.use { it.statSize } ?: -1
		if (size < 0) return@withContext null
		NewFile(name ?: uri.lastPathSegment.orEmpty(), size, getType(uri) ?: ANY_TYPE) { open(uri, "r") }
	} catch (_: IOException) {
		null
	} catch (_: SecurityException) {
		null
	}
}

/** Whoever gets the descriptor closes it. */
private suspend fun ContentResolver.open(uri: Uri, mode: String): Int? = withContext(Dispatchers.IO) {
	try {
		openFileDescriptor(uri, mode)?.use { it.detachFd() }
	} catch (_: IOException) {
		null
	} catch (_: SecurityException) {
		null
	}
}

/** Lets [write] fill the new file at [uri]. When that does not come to its end, there is no file. */
suspend fun ContentResolver.save(uri: Uri, write: suspend (file: Int) -> RuntimeErrorCode?): RuntimeErrorCode? {
	var isSaved = false
	try {
		val file = open(uri, "wt") ?: return RuntimeErrorCode.SinkFailure
		return write(file).also { isSaved = it == null }
	} finally {
		if (!isSaved) withContext(NonCancellable + Dispatchers.IO) { runCatching { DocumentsContract.deleteDocument(this@save, uri) } }
	}
}

private val UNITS = listOf("GB" to 1024.0 * 1024 * 1024, "MB" to 1024.0 * 1024, "KB" to 1024.0, "B" to 1.0)

/** The size of a file in the unit that says most. */
fun fileSize(bytes: Long, locale: Locale): String {
	val (unit, size) = UNITS.find { bytes >= it.second } ?: UNITS.last()
	return "${NumberFormat.getInstance(locale).apply { maximumFractionDigits = 1 }.format(bytes / size)} $unit"
}
