package com.bittery.mobile.platform

import android.content.ActivityNotFoundException
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.MatrixCursor
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelFileDescriptor
import android.os.ProxyFileDescriptorCallback
import android.os.storage.StorageManager
import android.provider.OpenableColumns
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import com.bittery.mobile.BitteryApp
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.CoreFailure
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AttachmentProjection
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import java.io.FileDescriptor
import java.io.FileNotFoundException
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** A file of an Item that another app shows. It is in memory only. */
class OpenedFile(val name: String, val type: String, content: FileDescriptor) {
	val id = UUID.randomUUID().toString()
	val size = Os.fstat(content).st_size
	private var content: FileDescriptor? = content

	/** Afterwards nobody reads anything, also whoever had opened it before. */
	@Synchronized
	fun close() {
		content?.let(Os::close)
		content = null
	}

	@Synchronized
	fun read(into: ByteArray, size: Int, offset: Long): Int =
		Os.pread(content ?: throw ErrnoException("read", OsConstants.EIO), into, 0, size, offset)
}

/**
 * The one file that somebody looks at in another app. It never lies on the storage of this phone, only the
 * app that they chose may read it, and it is gone with the next Lock.
 */
class OpenedFiles(private val context: Context, private val core: CoreClient, private val presence: Presence, private val scope: CoroutineScope) {
	@Volatile
	var file: OpenedFile? = null
		private set

	private var untilLock: Job? = null

	/** Answers with what went wrong. [onNoApp] says that nothing on this phone shows such a file. */
	suspend fun open(attachment: AttachmentProjection, onNoApp: () -> Unit): RuntimeErrorCode? {
		val memory = Os.memfd_create("file", 0)
		val own = ParcelFileDescriptor.dup(memory).detachFd()
		val outcome =
			try {
				core.request(RuntimeRequest.DownloadAttachment(attachment.accountId, attachment.attachmentId), own)
			} catch (gone: CancellationException) {
				Os.close(memory)
				throw gone
			}
		if (outcome is RuntimeOutcome.Failed) {
			Os.close(memory)
			return outcome.value.code
		}
		forget()
		val opened = OpenedFile(attachment.name, attachment.contentType.ifEmpty { ANY_TYPE }, memory)
		file = opened
		untilLock =
			scope.launch {
				core.observe(ObservationRequest.RuntimeStatus(attachment.accountId))
					.catch { failure -> if (failure is CoreFailure) emit(null) else throw failure }
					.first { status -> (status as RuntimeProjection.RuntimeStatus?)?.value?.accounts?.singleOrNull()?.access != AccountAccessState.Unlocked }
				forget()
			}
		val uri = Uri.Builder().scheme("content").authority(authorityOf(context)).path(opened.id).build()
		val view =
			Intent(Intent.ACTION_VIEW)
				.setDataAndType(uri, opened.type)
				.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
		try {
			context.startActivity(view)
			// A Lock would take the file away from the app that shows it.
			presence.awaitsAnswer = true
		} catch (_: ActivityNotFoundException) {
			forget()
			onNoApp()
		}
		return null
	}

	fun forget() {
		untilLock?.cancel()
		file?.close()
		file = null
	}
}

private fun authorityOf(context: Context) = "${context.packageName}.files"

/** Gives [OpenedFiles.file] to the one app that got its address. Nobody else may ask. */
class OpenedFileProvider : ContentProvider() {
	private val worker by lazy { HandlerThread("opened-file").apply { start() } }

	private fun fileAt(uri: Uri): OpenedFile? =
		(context?.applicationContext as? BitteryApp)?.openGraph?.openedFiles?.file?.takeIf { it.id == uri.lastPathSegment }

	override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
		val file = fileAt(uri).takeIf { mode == "r" } ?: throw FileNotFoundException()
		val storage = checkNotNull(context).getSystemService(StorageManager::class.java)
		// Every read comes back here, so what the other app holds is worth nothing after a Lock.
		val reads =
			object : ProxyFileDescriptorCallback() {
				override fun onGetSize() = file.size

				override fun onRead(offset: Long, size: Int, data: ByteArray) = file.read(data, size, offset)

				override fun onRelease() = Unit
			}
		return storage.openProxyFileDescriptor(ParcelFileDescriptor.MODE_READ_ONLY, reads, Handler(worker.looper))
	}

	override fun getType(uri: Uri) = fileAt(uri)?.type

	override fun query(uri: Uri, projection: Array<String>?, selection: String?, selectionArgs: Array<String>?, sortOrder: String?): MatrixCursor? {
		val file = fileAt(uri) ?: return null
		val known = mapOf<String, Any>(OpenableColumns.DISPLAY_NAME to file.name, OpenableColumns.SIZE to file.size)
		val columns = projection?.filter(known::containsKey) ?: known.keys
		return MatrixCursor(columns.toTypedArray()).apply { addRow(columns.map(known::getValue)) }
	}

	override fun onCreate() = true

	override fun insert(uri: Uri, values: ContentValues?) = null

	override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<String>?) = 0

	override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?) = 0
}
