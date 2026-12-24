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
import com.bittery.mobile.core.protocol.ActivityKind
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

private const val LOCK_JOB = 2

/** Core needs no more than this to tell use from no use. The shortest time is five minutes. */
private const val ACTIVITY_EVERY_MS = 10_000L

/** Tells Core what only Android knows: whether somebody looks at the app, uses it, and is online. */
class Presence(
	private val context: Context,
	private val core: CoreClient,
	private val activeAccount: ActiveAccount,
	private val scope: CoroutineScope,
) {
	private val covered = MutableStateFlow(true)
	private val jobs = context.getSystemService(JobScheduler::class.java)
	private val connectivity = context.getSystemService(ConnectivityManager::class.java)
	private var reportedAt = 0L

	/** Until Core has said that the time is not over yet, nothing of an open Account may be seen. */
	val isCovered: StateFlow<Boolean> = covered

	private val network =
		object : ConnectivityManager.NetworkCallback() {
			override fun onAvailable(network: Network) {
				scope.launch { core.request(RuntimeRequest.NetworkReturned) }
			}
		}

	fun come() {
		jobs.cancel(LOCK_JOB)
		connectivity.registerDefaultNetworkCallback(network)
		scope.launch {
			core.request(RuntimeRequest.RecheckDevice)
			covered.value = false
		}
	}

	fun leave() {
		covered.value = true
		connectivity.unregisterNetworkCallback(network)
		val accountId = activeAccount.id.value ?: return
		scope.launch {
			val answer = core.request(RuntimeRequest.LocalSecuritySettings(accountId)) as? RuntimeOutcome.Succeeded
			val time = (answer?.value as? RuntimeResponse.LocalSecuritySettings)?.inactivityTimeoutMs?.toLong() ?: return@launch
			// Android may freeze the app, and then its keys would lie in memory for longer than somebody wants.
			if (time > 0 && covered.value) jobs.schedule(wakeAfter(time))
		}
	}

	/** Somebody touches the screen or types. */
	fun use() {
		val now = SystemClock.elapsedRealtime()
		val accountId = activeAccount.id.value
		if (accountId == null || now - reportedAt < ACTIVITY_EVERY_MS) return
		reportedAt = now
		scope.launch { core.request(RuntimeRequest.RecordActivity(accountId, ActivityKind.Interaction)) }
	}

	private fun wakeAfter(time: Long) =
		JobInfo.Builder(LOCK_JOB, ComponentName(context, LockInTime::class.java))
			.setMinimumLatency(time)
			.build()
}

/** Wakes a frozen app, so that Core can lock itself. In a new process there is nothing to lock. */
class LockInTime : JobService() {
	override fun onStartJob(parameters: JobParameters): Boolean {
		val graph = (application as BitteryApp).openGraph ?: return false
		graph.scope.launch {
			graph.core.request(RuntimeRequest.RecheckDevice)
			jobFinished(parameters, false)
		}
		return true
	}

	override fun onStopJob(parameters: JobParameters) = false
}
