package com.bittery.mobile.core

import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.UserNotAuthenticatedException
import com.bittery.mobile.core.ffi.BiometricStatus
import com.bittery.mobile.core.ffi.DeviceKeys
import com.bittery.mobile.core.ffi.KeyException
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.PublicKey
import java.security.spec.MGF1ParameterSpec
import java.security.spec.X509EncodedKeySpec
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.OAEPParameterSpec
import javax.crypto.spec.PSource

private const val KEYSTORE = "AndroidKeyStore"
private const val DEVICE_KEY = "device"
private const val NONCE_BYTES = 12
private const val TAG_BITS = 128
private const val RSA_BITS = 2048

/** Android derives the mask of OAEP from SHA-1 on every version. The message itself is hashed with SHA-256. */
private val OAEP = OAEPParameterSpec("SHA-256", "MGF1", MGF1ParameterSpec.SHA1, PSource.PSpecified.DEFAULT)

/** The keys in the Keystore of Android. The app can use them and nobody can read them. */
class AndroidDeviceKeys(private val biometrics: BiometricManager, private val gate: BiometricGate) : DeviceKeys {
	private val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }

	override fun seal(plain: ByteArray): ByteArray = guarded {
		val cipher = aes()
		// Android makes the nonce, so that none is ever used twice.
		cipher.init(Cipher.ENCRYPT_MODE, deviceKey() ?: newDeviceKey())
		cipher.iv + cipher.doFinal(plain)
	}

	override fun unseal(sealed: ByteArray): ByteArray = guarded {
		val key = deviceKey() ?: throw KeyException.Invalidated()
		val cipher = aes()
		cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, sealed, 0, NONCE_BYTES))
		cipher.doFinal(sealed, NONCE_BYTES, sealed.size - NONCE_BYTES)
	}

	override fun biometricStatus() =
		when (biometrics.canAuthenticate(BIOMETRIC_STRONG)) {
			BiometricManager.BIOMETRIC_SUCCESS -> BiometricStatus.READY
			BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> BiometricStatus.NOT_ENROLLED
			else -> BiometricStatus.UNAVAILABLE
		}

	override fun sealForBiometrics(accountId: String, plain: ByteArray): ByteArray = guarded {
		val alias = alias(accountId)
		val inStore = store.getCertificate(alias)?.publicKey ?: newBiometricKey(alias)
		// Outside of the Keystore a public key works without a finger.
		val key = KeyFactory.getInstance(inStore.algorithm).generatePublic(X509EncodedKeySpec(inStore.encoded))
		rsa().apply { init(Cipher.ENCRYPT_MODE, key, OAEP) }.doFinal(plain)
	}

	override suspend fun unsealWithBiometrics(accountId: String, sealed: ByteArray, promptMessage: String): ByteArray {
		val cipher = guarded {
			val key = store.getKey(alias(accountId), null) as PrivateKey? ?: throw KeyException.Invalidated()
			rsa().apply { init(Cipher.DECRYPT_MODE, key, OAEP) }
		}
		val released = gate.release(cipher, promptMessage)
		return guarded { released.doFinal(sealed) }
	}

	override fun forgetBiometrics(accountId: String) = guarded { store.deleteEntry(alias(accountId)) }

	private fun alias(accountId: String) = "biometric:$accountId"

	private fun aes() = Cipher.getInstance("AES/GCM/NoPadding")

	private fun rsa() = Cipher.getInstance("RSA/ECB/OAEPPadding")

	private fun deviceKey() = store.getKey(DEVICE_KEY, null) as SecretKey?

	private fun newDeviceKey(): SecretKey {
		val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
		val spec =
			KeyGenParameterSpec.Builder(DEVICE_KEY, purposes)
				.setKeySize(256)
				.setBlockModes(KeyProperties.BLOCK_MODE_GCM)
				.setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
		// Earlier versions lose the key for no reason, as their documentation says.
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) spec.setUnlockedDeviceRequired(true)
		return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE).apply { init(spec.build()) }.generateKey()
	}

	private fun newBiometricKey(alias: String): PublicKey {
		val spec =
			KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_DECRYPT)
				.setKeySize(RSA_BITS)
				.setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_SHA1)
				.setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_OAEP)
				.setUserAuthenticationRequired(true)
				// Once for every use, and only a strong sensor counts.
				.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
				.setInvalidatedByBiometricEnrollment(true)
				.build()
		val generator = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, KEYSTORE)
		return generator.apply { initialize(spec) }.generateKeyPair().public
	}

	/** Core only has to know whether trying again helps. What exactly went wrong stays here. */
	private inline fun <T> guarded(action: () -> T): T =
		try {
			action()
		} catch (known: KeyException) {
			throw known
		} catch (_: KeyPermanentlyInvalidatedException) {
			throw KeyException.Invalidated()
		} catch (_: AEADBadTagException) {
			throw KeyException.Invalidated()
		} catch (_: UserNotAuthenticatedException) {
			throw KeyException.Failed()
		} catch (_: Exception) {
			throw KeyException.Unavailable()
		}
}
