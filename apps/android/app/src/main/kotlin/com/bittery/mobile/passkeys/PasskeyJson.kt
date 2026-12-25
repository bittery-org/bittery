package com.bittery.mobile.passkeys

import com.bittery.mobile.core.protocol.CreatedPasskey
import com.bittery.mobile.core.protocol.PasskeyAssertion
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

/** The only algorithm that Core signs with. */
private const val ES256 = -7

/** `null` for something that is no request, whoever has written it. */
fun passkeyWish(json: String): PasskeyWish? = objectIn(json)?.let(::PasskeyWish)

fun newPasskeyWish(json: String): NewPasskeyWish? = objectIn(json)?.let(::NewPasskeyWish)

private fun objectIn(json: String) =
	try {
		Json.parseToJsonElement(json) as? JsonObject
	} catch (_: SerializationException) {
		null
	}

/** What a website or an app writes when somebody signs in, as WebAuthn spells it. */
class PasskeyWish(private val all: JsonObject) {
	val rpId = all.text("rpId")
	val challenge = all.text("challenge").orEmpty()
	val allowed = all.ids("allowCredentials")
	val needsPerson = wantsPerson(all)
}

/** What it writes for a new one. */
class NewPasskeyWish(private val all: JsonObject) {
	private val user = all.part("user")
	val rpId = all.part("rp").text("id")
	val rpName = all.part("rp").text("name") ?: rpId.orEmpty()
	val userId = user.text("id").orEmpty()
	val userName = user.text("name").orEmpty()
	val userDisplayName = user.text("displayName").orEmpty()
	val challenge = all.text("challenge").orEmpty()
	val excluded = all.ids("excludeCredentials")
	val needsPerson = wantsPerson(all.part("authenticatorSelection"))
	val isPossible = (all["pubKeyCredParams"] as? JsonArray).orEmpty().any { ((it as? JsonObject)?.get("alg") as? JsonPrimitive)?.intOrNull == ES256 }
}

/** "Preferred" is what a website gets that says nothing, and here somebody can always prove it. */
private fun wantsPerson(from: JsonObject) = from.text("userVerification") != "discouraged"

private fun JsonObject.text(name: String) = (get(name) as? JsonPrimitive)?.contentOrNull

private fun JsonObject.part(name: String) = get(name) as? JsonObject ?: JsonObject(emptyMap())

private fun JsonObject.ids(name: String) = (get(name) as? JsonArray).orEmpty().mapNotNull { (it as? JsonObject)?.text("id") }

fun answerOf(assertion: PasskeyAssertion): String =
	credential(assertion.credentialId) {
		put("clientDataJSON", assertion.clientDataJson)
		put("authenticatorData", assertion.authenticatorData)
		put("signature", assertion.signature)
		put("userHandle", assertion.userHandle)
	}

fun answerOf(created: CreatedPasskey): String =
	credential(created.credentialId) {
		put("clientDataJSON", created.clientDataJson)
		put("attestationObject", created.attestationObject)
		put("authenticatorData", created.authenticatorData)
		put("publicKey", created.publicKey)
		put("publicKeyAlgorithm", ES256)
		putJsonArray("transports") { created.transports.forEach { add(JsonPrimitive(it)) } }
	}

private fun credential(id: String, response: JsonObjectBuilder.() -> Unit) =
	buildJsonObject {
		put("id", id)
		put("rawId", id)
		put("type", "public-key")
		put("authenticatorAttachment", "platform")
		putJsonObject("response", response)
		putJsonObject("clientExtensionResults") {}
	}
		.toString()
