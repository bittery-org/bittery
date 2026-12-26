package com.bittery.mobile.ui

import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ErrorCode
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.TeamPageProblem
import com.bittery.mobile.platform.fileSize
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class SaidTest {
	@Test
	fun `whoever has no room for a file reads how much there is`() {
		val problem = TeamPageProblem(code = ErrorCode.FileLimitReached, limitMegabytes = 5_120, message = "", requestId = "", retryAfterSeconds = null, retryable = false, status = 409)
		assertEquals(Said(R.string.error_file_limit, 5_120), RuntimeError(RuntimeErrorCode.FileLimitReached, "", problem).said)
		assertEquals("nothing else has a size", Said(R.string.error_server_problem), RuntimeError(RuntimeErrorCode.RetryableTransport, "", problem).said)
		assertEquals("5 GB", fileSize(5_120L * 1024 * 1024, Locale.GERMAN))
	}
}
