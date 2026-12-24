package com.bittery.mobile.core

import com.bittery.mobile.core.ffi.BiometricStatus
import com.bittery.mobile.core.ffi.DeviceKeys
import com.bittery.mobile.core.ffi.KeyException
import java.security.SecureRandom
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel

/** The keys of a phone in the memory of a test. Whoever keeps it keeps the phone. */
class TestKeys : DeviceKeys {
	private var device = newKey()
	private val biometric = mutableMapOf<String, SecretKey>()

	/** What the next prompt does. */
	enum class Finger { Fits, Slips, Waits }

	var finger = Finger.Fits
	val prompts = Channel<String>(Channel.UNLIMITED)
	val closedPrompts = Channel<Unit>(Channel.UNLIMITED)

	fun loseEverything() {
		device = newKey()
	}

	fun addFinger() = biometric.clear()

	override fun seal(plain: ByteArray) = seal(device, plain)

	override fun unseal(sealed: ByteArray) = open(device, sealed)

	override fun biometricStatus() = BiometricStatus.READY

	override fun sealForBiometrics(accountId: String, plain: ByteArray) =
		seal(biometric.getOrPut(accountId, ::newKey), plain)

	override suspend fun unsealWithBiometrics(accountId: String, sealed: ByteArray, promptMessage: String): ByteArray {
		prompts.send(promptMessage)
		when (finger) {
			Finger.Fits -> Unit
			Finger.Slips -> throw KeyException.Failed()
			Finger.Waits ->
				try {
					awaitCancellation()
				} finally {
					closedPrompts.trySend(Unit)
				}
		}
		return open(biometric[accountId] ?: throw KeyException.Invalidated(), sealed)
	}

	override fun forgetBiometrics(accountId: String) {
		biometric.remove(accountId)
	}

	private fun newKey(): SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

	private fun seal(key: SecretKey, plain: ByteArray): ByteArray {
		val nonce = ByteArray(12).also(SecureRandom()::nextBytes)
		return nonce + cipher(Cipher.ENCRYPT_MODE, key, nonce).doFinal(plain)
	}

	private fun open(key: SecretKey, sealed: ByteArray): ByteArray =
		try {
			cipher(Cipher.DECRYPT_MODE, key, sealed.copyOf(12)).doFinal(sealed, 12, sealed.size - 12)
		} catch (_: AEADBadTagException) {
			throw KeyException.Invalidated()
		}

	private fun cipher(mode: Int, key: SecretKey, nonce: ByteArray) =
		Cipher.getInstance("AES/GCM/NoPadding").apply { init(mode, key, GCMParameterSpec(128, nonce)) }
}
