package com.bittery.mobile.core

import com.bittery.mobile.core.ffi.BitteryCore
import com.bittery.mobile.core.ffi.CoreConfig
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import java.io.File
import java.util.UUID
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.produceIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeNotNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The real Core through the real binding: JSON, threads, freeing, and the prompt that Kotlin shows. */
class RealCoreTest {
	@get:Rule val folder = TemporaryFolder()

	private val keys = TestKeys()

	private suspend fun open(directory: File = folder.root) =
		BitteryCore.open(CoreConfig(directory.path, "1.0.0"), keys)

	private fun client() = NativeCoreClient { open() }

	private val status = ObservationRequest.RuntimeStatus(accountId = null)

	private fun test(body: suspend () -> Unit) = runBlocking { withTimeout(60.seconds) { body() } }

	@Test
	fun `a new Device has no Account, and nobody answers at a closed door`() = test {
		val core = client()
		val shown = core.observe(status).first() as RuntimeProjection.RuntimeStatus
		assertEquals(emptyList<Any>(), shown.value.accounts)
		val outcome =
			core.request(
				RuntimeRequest.SignIn("lena@brandt.example", false, "correct horse battery", SECRET_KEY, "http://127.0.0.1:1"),
			)
		assertEquals(RuntimeErrorCode.ConnectionRequired, (outcome as RuntimeOutcome.Failed).value.code)
		core.shutdown()
	}

	@Test
	fun `databases that cannot be read are told, and a reset opens empty ones`() = test {
		File(folder.root, "replica.sqlite").writeText("not a database")
		val core = client()
		val failure = runCatching { core.observe(status).first() }.exceptionOrNull() as CoreFailure
		assertEquals(RuntimeErrorCode.StorageUnavailable, failure.code)
		assertTrue(core.request(RuntimeRequest.InspectLocalData) is RuntimeOutcome.Succeeded)
		assertTrue(core.request(RuntimeRequest.ResetLocalData) is RuntimeOutcome.Succeeded)
		assertTrue(core.observe(status).first() is RuntimeProjection.RuntimeStatus)
		core.shutdown()
	}

	@Test
	fun `whoever stops observing hears nothing more, and many can come and go`() = test {
		val core = client()
		repeat(200) { core.observe(status).first() }
		coroutineScope {
			val frames = core.observe(status).produceIn(this)
			frames.receive()
			frames.cancel()
		}
		core.shutdown()
	}

	/** From a new Account to its last trace on this Device. */
	@Test
	fun `an Account signs up, locks, opens with a finger, comes back after a restart and leaves`() = test {
		val server = System.getenv("BITTERY_TEST_SERVER")
		assumeNotNull(server)
		val raw = open()
		raw.ask("prepareSignup")
		val signedUp =
			raw.ask("completeSignup") {
				put("serverUrl", server)
				put("email", "lena-${UUID.randomUUID()}@brandt.example")
				put("name", "Lena Brandt")
				put("vaultName", "Privat")
				put("masterPassword", PASSWORD)
				put("invitationToken", JsonPrimitive(System.getenv("BITTERY_TEST_INVITATION")))
				put("insecureTransportConfirmed", false)
			}
		val accountId = signedUp.getValue("accountId").jsonPrimitive.content
		raw.ask("setBiometricEnabled") {
			put("accountId", accountId)
			put("enabled", true)
		}
		raw.shutdown()
		raw.close()

		// Another process of the same phone.
		val core = client()
		coroutineScope {
			val shown = core.observe(status).produceIn(this)
			shown.until { it.singleOrNull()?.access == AccountAccessState.Locked }

			keys.finger = TestKeys.Finger.Slips
			assertFalse(core.touch(accountId))
			keys.finger = TestKeys.Finger.Fits
			assertTrue(core.touch(accountId))
			shown.until { it.singleOrNull()?.access == AccountAccessState.Unlocked }
			repeat(2) { assertEquals("Bittery entsperren", keys.prompts.receive()) }

			// A Lock takes an open prompt away.
			core.request(RuntimeRequest.Lock(accountId))
			keys.finger = TestKeys.Finger.Waits
			val waiting = launch { assertFalse(core.touch(accountId)) }
			keys.prompts.receive()
			core.request(RuntimeRequest.Lock(accountId))
			keys.closedPrompts.receive()
			waiting.join()

			val wrong = core.request(RuntimeRequest.QuickUnlock(accountId, "wrong password"))
			assertEquals(RuntimeErrorCode.CredentialsRejected, (wrong as RuntimeOutcome.Failed).value.code)
			assertTrue(core.request(RuntimeRequest.QuickUnlock(accountId, PASSWORD)) is RuntimeOutcome.Succeeded)

			val left = core.request(RuntimeRequest.RemoveAccount(accountId)) as RuntimeOutcome.Succeeded
			assertTrue(left.value is RuntimeResponse.Teardown)
			shown.until { it.isEmpty() }
			shown.cancel()
		}
		core.shutdown()
		val traces = folder.root.walk().filter { it.isFile && accountId in it.readText(Charsets.ISO_8859_1) }
		assertEquals(emptyList<File>(), traces.toList())
	}

	private suspend fun ReceiveChannel<RuntimeProjection?>.until(isReached: (List<AccountStatus>) -> Boolean) {
		while (true) if (isReached((receive() as RuntimeProjection.RuntimeStatus).value.accounts)) return
	}

	private suspend fun CoreClient.touch(accountId: String): Boolean {
		val outcome = request(RuntimeRequest.BiometricUnlock(accountId, "Bittery entsperren")) as RuntimeOutcome.Succeeded
		return (outcome.value as RuntimeResponse.BiometricUnlock).accounts.single().failure == null
	}

	/** For what no screen of the app asks, so that its protocol stays as small as the app. */
	private suspend fun BitteryCore.ask(
		type: String,
		fields: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {},
	): JsonObject {
		val request = buildJsonObject {
			put("type", type)
			fields()
		}
		val outcome = Json.parseToJsonElement(request(request.toString())).jsonObject
		assertEquals("$type: $outcome", "succeeded", outcome.getValue("type").jsonPrimitive.content)
		return outcome.getValue("value").jsonObject
	}

	private companion object {
		const val PASSWORD = "correct horse battery staple"
		const val SECRET_KEY = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"
	}
}
