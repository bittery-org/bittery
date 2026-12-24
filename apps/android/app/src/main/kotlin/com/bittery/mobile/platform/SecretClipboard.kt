package com.bittery.mobile.platform

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.os.PersistableBundle
import android.os.SystemClock
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** So long a secret stays on the clipboard. */
val SECRET_STAYS = 30.seconds

private const val CLEAR_JOB = 1

/** `ClipDescription.EXTRA_IS_SENSITIVE`, which older versions do not know yet but keyboards already read. */
private const val IS_SENSITIVE = "android.content.extra.IS_SENSITIVE"

interface Clipboard {
	/** What was copied last, and until when it stays if it is a secret. */
	val copied: StateFlow<Copied?>

	/** [place] is where it stands in the app, so that a list and a page show the same copy. */
	fun copy(place: String, text: String, isSecret: Boolean)
}

data class Copied(
	val place: String,
	/** On the clock that also runs while the phone sleeps. `null` for what is no secret. */
	val until: Long?,
)

/** The clipboard of Android. Every app can read it, so a secret does not stay there. */
class SecretClipboard(private val context: Context, private val scope: CoroutineScope) : Clipboard {
	private val clipboard = context.getSystemService(ClipboardManager::class.java)
	private val jobs = context.getSystemService(JobScheduler::class.java)
	override val copied = MutableStateFlow<Copied?>(null)
	private var clearing: Job? = null

	override fun copy(place: String, text: String, isSecret: Boolean) {
		clearing?.cancel()
		jobs.cancel(CLEAR_JOB)
		val clip = ClipData.newPlainText(null, text)
		// Keyboards and the preview of Android do not show it then.
		if (isSecret) clip.description.extras = PersistableBundle().apply { putBoolean(IS_SENSITIVE, true) }
		clipboard.setPrimaryClip(clip)
		val stays = SECRET_STAYS.inWholeMilliseconds
		copied.value = Copied(place, if (isSecret) SystemClock.elapsedRealtime() + stays else null)
		clearing = scope.launch {
			if (isSecret) jobs.schedule(clearLater(stays))
			delay(if (isSecret) stays else SHOWN_MS)
			copied.value = null
			if (isSecret) {
				clipboard.clearPrimaryClip()
				jobs.cancel(CLEAR_JOB)
			}
		}
	}

	/** Android may freeze the app as soon as somebody leaves it, and then only this still runs. */
	private fun clearLater(after: Long) =
		JobInfo.Builder(CLEAR_JOB, ComponentName(context, ClearClipboard::class.java))
			.setMinimumLatency(after)
			.build()

	private companion object {
		/** The check mark at what is no secret. */
		const val SHOWN_MS = 1_600L
	}
}

/** It does not know what lies there: Android tells that only to the app somebody looks at. */
class ClearClipboard : JobService() {
	override fun onStartJob(parameters: JobParameters): Boolean {
		getSystemService(ClipboardManager::class.java).clearPrimaryClip()
		return false
	}

	override fun onStopJob(parameters: JobParameters) = false
}
