package com.bittery.mobile.core

import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import kotlinx.coroutines.flow.Flow

/** The one way to the Runtime. It owns keys, data and policy; the app asks and shows. */
interface CoreClient {
	suspend fun request(request: RuntimeRequest): RuntimeOutcome

	/**
	 * Every value is the whole state. `null` says that nothing of the last one may be shown any more, because
	 * the Account locked. Ends with a [CoreFailure] when there is nothing to observe, such as storage that
	 * cannot be read.
	 */
	fun observe(observation: ObservationRequest): Flow<RuntimeProjection?>
}

/** Says only the code. What Core writes beside it is not for a person and not for a log. */
class CoreFailure(val code: RuntimeErrorCode) : Exception(code.name)
