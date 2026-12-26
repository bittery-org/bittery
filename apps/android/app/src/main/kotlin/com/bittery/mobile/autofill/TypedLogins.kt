package com.bittery.mobile.autofill

import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** What somebody typed somewhere else and may want to save. */
class Typed(val asking: Asking, val userName: String, val password: String)

/** Holds one of them until it is answered, and never for long. It is written nowhere. */
class TypedLogins(private val scope: CoroutineScope) {
	private val last = MutableStateFlow<Typed?>(null)
	private var end: Job? = null
	val waiting: StateFlow<Typed?> = last

	fun keep(typed: Typed) {
		last.value = typed
		end?.cancel()
		end = scope.launch {
			delay(3.minutes)
			last.value = null
		}
	}

	/** Not another one that came after it. */
	fun forget(typed: Typed) {
		if (last.value !== typed) return
		end?.cancel()
		last.value = null
	}
}
