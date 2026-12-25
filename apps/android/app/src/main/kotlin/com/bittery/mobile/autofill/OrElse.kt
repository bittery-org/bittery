package com.bittery.mobile.autofill

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Another app has written what is read here, and it must not end this process with it. So whatever goes wrong
 * gives [nothing], also something that is nested too deep.
 */
inline fun <T> readOr(nothing: T, read: () -> T): T =
	try {
		read()
	} catch (cancelled: CancellationException) {
		throw cancelled
	} catch (_: Exception) {
		nothing
	} catch (_: StackOverflowError) {
		nothing
	} catch (_: OutOfMemoryError) {
		nothing
	}

/** The same away from the main thread, because it can take long. */
suspend fun <T> orElse(nothing: T, work: suspend () -> T): T = readOr(nothing) { withContext(Dispatchers.Default) { work() } }
