package com.bittery.mobile.passkeys

import com.bittery.mobile.core.protocol.CreatedPasskey
import com.bittery.mobile.core.protocol.PasskeyAssertion
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PasskeyJsonTest {
	private fun passkey(json: String) = checkNotNull(passkeyWish(json))

	@Test
	fun `what is no request is told apart from one`() {
		for (json in listOf("", "{", "[]", "null", "7", "{\"challenge\":", "[".repeat(100_000))) {
			assertNull(json.take(20), passkeyWish(json))
			assertNull(json.take(20), newPasskeyWish(json))
		}
		val odd = checkNotNull(newPasskeyWish("""{"rp":7,"user":[],"pubKeyCredParams":{},"excludeCredentials":[1,null]}"""))
		assertFalse(odd.isPossible)
		assertEquals(emptyList<String>(), odd.excluded)
	}

	@Test
	fun `what a website asks for is read as it wrote it`() {
		val wish = passkey("""{"challenge":"abc","rpId":"shop.example","allowCredentials":[{"id":"one","type":"public-key"}],"userVerification":"discouraged","timeout":60000}""")
		assertEquals(listOf("shop.example", "abc", listOf("one"), false), listOf(wish.rpId, wish.challenge, wish.allowed, wish.needsPerson))
		val short = passkey("""{"challenge":"abc"}""")
		assertNull(short.rpId)
		assertTrue("nobody has said that it does not matter", short.needsPerson)
	}

	@Test
	fun `a new passkey needs a signature that Bittery can make`() {
		fun wish(algorithm: Int) =
			newPasskeyWish(
				"""{"rp":{"id":"shop.example","name":"Shop"},"user":{"id":"dXNlcg","name":"lena","displayName":"Lena Brandt"},"challenge":"abc",
				"pubKeyCredParams":[{"type":"public-key","alg":$algorithm}],"excludeCredentials":[{"id":"old"}],"authenticatorSelection":{"userVerification":"required"}}""",
			)
				.let(::checkNotNull)
		val wish = wish(-7)
		assertEquals(listOf("Shop", "dXNlcg", "lena", "Lena Brandt", listOf("old"), true), listOf(wish.rpName, wish.userId, wish.userName, wish.userDisplayName, wish.excluded, wish.needsPerson))
		assertTrue(wish.isPossible)
		assertFalse(wish(-257).isPossible)
	}

	@Test
	fun `the answer has the names of WebAuthn`() {
		fun read(json: String) = Json.parseToJsonElement(json).jsonObject
		val signed = read(answerOf(PasskeyAssertion(authenticatorData = "data", clientDataJson = "client", credentialId = "id", signature = "signature", userHandle = "user")))
		assertEquals(listOf("id", "id", "public-key"), listOf("id", "rawId", "type").map { signed.getValue(it).jsonPrimitive.content })
		assertEquals(setOf("clientDataJSON", "authenticatorData", "signature", "userHandle"), signed.getValue("response").jsonObject.keys)
		val made = read(answerOf(CreatedPasskey(attestationObject = "attestation", authenticatorData = "data", clientDataJson = "client", credentialId = "id", publicKey = "key", transports = listOf("internal"))))
		assertEquals("-7", made.getValue("response").jsonObject.getValue("publicKeyAlgorithm").jsonPrimitive.content)
	}
}
