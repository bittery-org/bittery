package com.bittery.mobile.core

import com.bittery.mobile.core.ffi.BitteryCore
import com.bittery.mobile.core.ffi.CoreException
import com.bittery.mobile.core.ffi.InternalException
import com.bittery.mobile.core.ffi.ProjectionSink
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json

/** The Runtime in Rust. It opens with the first question, and again after its databases could not be read. */
class NativeCoreClient(
	private val worker: CoroutineDispatcher = Dispatchers.Default,
	private val open: suspend () -> BitteryCore,
) : CoreClient {
	private val turn = Mutex()
	private var core: BitteryCore? = null

	private suspend fun core() = turn.withLock { core ?: open().also { core = it } }

	/** The next question opens a new one, which reads the databases again. */
	private suspend fun leave(old: BitteryCore) =
		withContext(NonCancellable) {
			turn.withLock {
				if (core !== old) return@withLock
				core = null
				old.use { runCatching { it.shutdown() } }
			}
		}

	override suspend fun request(request: RuntimeRequest): RuntimeOutcome = ask { it.request(Json.encodeToString(request)) }

	override suspend fun request(request: RuntimeRequest, file: Int): RuntimeOutcome =
		ask { it.requestWithFile(Json.encodeToString(request), file) }

	private suspend fun ask(question: suspend (BitteryCore) -> String): RuntimeOutcome =
		withContext(worker) {
			val core =
				try {
					core()
				} catch (refused: CoreException) {
					return@withContext failed(refused.code)
				}
			val answer =
				try {
					question(core)
				} catch (_: InternalException) {
					// Rust stopped in the middle of it. What it says about that is not for a person.
					return@withContext failed(RuntimeErrorCode.InvariantViolation)
				}
			val outcome =
				try {
					read<RuntimeOutcome>(answer)
				} catch (unknown: CoreFailure) {
					return@withContext failed(unknown.code)
				}
			if ((outcome as? RuntimeOutcome.Succeeded)?.value is RuntimeResponse.LocalDataReset) leave(core)
			outcome
		}

	override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> =
		callbackFlow {
				val core =
					try {
						core()
					} catch (refused: CoreException) {
						throw CoreFailure(refused.code)
					}
				val sink =
					object : ProjectionSink {
						// On a thread of Rust that holds a lock: hand it on and return.
						override fun publish(projectionJson: String) {
							trySend(projectionJson)
						}

						override fun retract() {
							trySend(null)
						}
					}
				val handle =
					try {
						core.observe(Json.encodeToString(observation), sink)
					} catch (refused: CoreException) {
						if (refused.code == RuntimeErrorCode.StorageUnavailable) leave(core)
						throw CoreFailure(refused.code)
					}
				awaitClose { handle.close() }
			}
			// Every frame that the app asks for is complete, so only the newest one matters.
			.conflate()
			.map { frame -> frame?.let { read<RuntimeProjection>(it) } }
			.flowOn(worker)

	override suspend fun picture(url: String): ByteArray? =
		try {
			core().picture(url)
		} catch (_: CoreException) {
			null
		}

	suspend fun shutdown() = turn.withLock { core }?.let { leave(it) } ?: Unit
}

/**
 * What Core has written is never part of a failure. It may be a password, and the message of a crash is
 * stored by Android and shown to others.
 */
internal inline fun <reified T> read(json: String): T =
	try {
		Json.decodeFromString<T>(json)
	} catch (_: IllegalArgumentException) {
		throw CoreFailure(RuntimeErrorCode.InvariantViolation)
	}

private fun failed(code: RuntimeErrorCode) = RuntimeOutcome.Failed(RuntimeError(code, ""))

private val CoreException.code: RuntimeErrorCode
	get() = Json.decodeFromString("\"${(this as CoreException.Refused).code}\"")
