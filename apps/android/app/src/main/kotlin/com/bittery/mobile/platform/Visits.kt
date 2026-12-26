package com.bittery.mobile.platform

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Leaving and coming back. One is over before the next begins, however fast somebody does both. */
class Visits(private val scope: CoroutineScope) {
	private val covered = MutableStateFlow(true)

	/** Until Core has said that the time is not over yet, nothing of an open Account may be seen. */
	val isCovered: StateFlow<Boolean> = covered

	/** Whoever waits for it first is first. */
	private val turn = Mutex()
	private var departures = 0

	fun come(look: suspend () -> Unit) {
		val visit = departures
		scope.launch {
			inTurn(look)
			// Somebody may have left again meanwhile. Then the next visit has a look of its own.
			if (visit == departures) covered.value = false
		}
	}

	fun leave(say: suspend () -> Unit) {
		departures++
		covered.value = true
		scope.launch { inTurn(say) }
	}

	/** For whoever looks at an open Account without a visit. If somebody has just left, it may lock first. */
	suspend fun <T> inTurn(action: suspend () -> T): T = turn.withLock { action() }
}
