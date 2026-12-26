package com.bittery.mobile.platform

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.os.SystemClock
import com.bittery.mobile.ActiveAccount
import com.bittery.mobile.BitteryApp
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

private const val LOCK_JOB = 2

/** Tells Core what only Android knows: whether somebody looks at the app, uses it, and is online. */
class Presence(
	private val context: Context,
	private val core: CoreClient,
	activeAccount: ActiveAccount,
	private val scope: CoroutineScope,
) {
	private val covered = MutableStateFlow(true)

	/** Windows that are seen. The next one comes before the last one goes. */
	private var windows = 0
	private val jobs = context.getSystemService(JobScheduler::class.java)
	private val connectivity = context.getSystemService(ConnectivityManager::class.java)
	private val idleness = Idleness(core, activeAccount, SystemClock::elapsedRealtime)

	/** Until Core has said that the time is not over yet, nothing of an open Account may be seen. */
	val isCovered: StateFlow<Boolean> = covered

	/**
	 * The app has opened something of the phone itself: a page to choose a file, or another app that shows one.
	 * Whoever is there has not left.
	 */
	var awaitsAnswer = false

	/** Each keeps what somebody is writing. That comes first, because Core may lock once somebody has left. */
	val writers = mutableSetOf<suspend () -> Unit>()

	private val network =
		object : ConnectivityManager.NetworkCallback() {
			override fun onAvailable(network: Network) {
				scope.launch { core.request(RuntimeRequest.NetworkReturned) }
			}
		}

	fun come() {
		if (windows++ > 0) return
		jobs.cancel(LOCK_JOB)
		connectivity.registerDefaultNetworkCallback(network)
		scope.launch {
			// Somebody may have changed it, here or in the settings of Android.
			core.request(RuntimeRequest.SetLanguage(context.inOwnLanguage().resources.language))
			core.request(RuntimeRequest.RecheckDevice)
			// Somebody may have left again before Core has answered.
			covered.value = windows == 0
		}
	}

	/** [isStaying] says that a window goes only to come again, for example in another language. */
	fun leave(isStaying: Boolean) {
		if (--windows > 0) return
		covered.value = true
		connectivity.unregisterNetworkCallback(network)
		val awaitsAnswer = awaitsAnswer || isStaying
		scope.launch {
			for (keep in writers.toList()) keep()
			sayLeft(awaitsAnswer)
		}
	}

	/**
	 * Core locks at once, or by itself in time as long as it runs. But Android may freeze the app, and then its keys
	 * would lie in memory for longer than somebody wants. So it has to be woken for that.
	 */
	private suspend fun sayLeft(awaitsAnswer: Boolean) {
		val left = core.answer(RuntimeRequest.AppLeft(awaitsAnswer)) as? RuntimeResponse.AppLeft
		val time = left?.locksInMs ?: return
		if (covered.value) jobs.schedule(wakeAfter(time))
	}

	/** Woken in the background, where nobody can leave once more. Another Account may still be open. */
	suspend fun lockInTime() {
		core.request(RuntimeRequest.RecheckDevice)
		sayLeft(awaitsAnswer = true)
	}

	/** Somebody touches the screen or types. */
	fun use() {
		scope.launch { idleness.use() }
	}

	private fun wakeAfter(time: Long) =
		JobInfo.Builder(LOCK_JOB, ComponentName(context, LockInTime::class.java))
			.setMinimumLatency(time)
			.build()
}

/**
 * Wakes a frozen app, so that Core can lock itself. While the phone lies still, Android waits with it until somebody
 * takes it up. In a new process there is nothing to lock.
 */
class LockInTime : JobService() {
	override fun onStartJob(parameters: JobParameters): Boolean {
		val graph = (application as BitteryApp).openGraph ?: return false
		graph.scope.launch {
			graph.presence.lockInTime()
			jobFinished(parameters, false)
		}
		return true
	}

	override fun onStopJob(parameters: JobParameters) = false
}
