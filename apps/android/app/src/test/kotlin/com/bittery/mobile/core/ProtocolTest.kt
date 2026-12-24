package com.bittery.mobile.core

import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Test

class ProtocolTest {
	@Test
	fun `a request has the spelling of the Runtime`() {
		val request: RuntimeRequest = RuntimeRequest.QuickUnlock("account", "correct horse")
		assertEquals(
			"""{"type":"quickUnlock","accountId":"account","masterPassword":"correct horse"}""",
			Json.encodeToString(request),
		)
	}

	@Test
	fun `what may be left out has its usual value`() {
		val json =
			"""{"type":"runtimeStatus","value":{"accountId":null,"closed":false,"revision":"18446744073709551615",
			"accounts":[{"accountId":"a","access":"signedOut","replicaRevision":"0"}]}}"""
		val status = (Json.decodeFromString<RuntimeProjection>(json) as RuntimeProjection.RuntimeStatus).value
		assertEquals("18446744073709551615", status.revision)
		assertEquals(AccountAccessState.SignedOut, status.accounts.single().access)
		assertEquals(0, status.accounts.single().unsavedChanges)
	}

	@Test
	fun `a failure keeps its code`() {
		val json = """{"type":"failed","value":{"code":"RATE_LIMITED","message":"slow down"}}"""
		val failed = Json.decodeFromString<RuntimeOutcome>(json) as RuntimeOutcome.Failed
		assertEquals(RuntimeErrorCode.RateLimited, failed.value.code)
	}

	@Test
	fun `an answer that nobody understands is not repeated in the failure`() {
		val answer = """{"type":"succeeded","value":{"type":"ofTomorrow","value":"correct horse"}}"""
		val failure = assertThrows(CoreFailure::class.java) { read<RuntimeOutcome>(answer) }
		assertFalse(failure.stackTraceToString().contains("horse"))
	}

	@Test
	fun `nothing printed shows a value`() {
		val request = RuntimeRequest.SignIn("lena@brandt.example", false, "correct horse", "A3-SECRET", "https://b.example")
		assertEquals("SignIn", request.toString())
	}
}
