package com.bittery.mobile.core

import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch

/** The one way to the Runtime. It owns keys, data and policy; the app asks and shows. */
interface CoreClient {
	suspend fun request(request: RuntimeRequest): RuntimeOutcome

	/**
	 * An upload reads [file] and a download writes it. The descriptor is given away: it is closed whatever
	 * becomes of the request.
	 */
	suspend fun request(request: RuntimeRequest, file: Int): RuntimeOutcome = error("no files here")

	/**
	 * Every value is the whole state. `null` says that nothing of the last one may be shown any more: the
	 * Account locked, or a Vault is gone, and then the rest comes again at once. Ends with a [CoreFailure] when
	 * there is nothing to observe, such as storage that cannot be read.
	 */
	fun observe(observation: ObservationRequest): Flow<RuntimeProjection?>

	/** The sign of a website, or `null` if there is none. Nothing about an Account is sent for it. */
	suspend fun picture(url: String): ByteArray? = null
}

/** What Core says, or nothing when it refuses. */
suspend fun CoreClient.answer(request: RuntimeRequest): RuntimeResponse? = (request(request) as? RuntimeOutcome.Succeeded)?.value

/** Why Core refuses, or nothing when it has done it. */
val RuntimeOutcome.failure: RuntimeError? get() = (this as? RuntimeOutcome.Failed)?.value
val RuntimeOutcome.problem: RuntimeErrorCode? get() = failure?.code

/** For a page behind the gate. When there is nothing to observe, it shows nothing, and the gate says why. */
fun CoreClient.observeOpen(observation: ObservationRequest): Flow<RuntimeProjection?> =
	observe(observation).catch { failure -> if (failure is CoreFailure) emit(null) else throw failure }

/** Says only the code. What Core writes beside it is not for a person and not for a log. */
class CoreFailure(val code: RuntimeErrorCode) : Exception(code.name)
