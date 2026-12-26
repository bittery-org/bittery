package com.bittery.mobile.core

import android.hardware.biometrics.BiometricManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.bittery.mobile.core.ffi.KeyException
import java.security.KeyStore
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith

/** The real Keystore. What needs a finger is in the list of things to try by hand. */
@RunWith(AndroidJUnit4::class)
class DeviceKeysTest {
	private fun keys(): AndroidDeviceKeys {
		val context = InstrumentationRegistry.getInstrumentation().targetContext
		return AndroidDeviceKeys(context.getSystemService(BiometricManager::class.java), BiometricGate(context))
	}

	@Test
	fun aSealedSecretOpensAgainAlsoAfterARestart() {
		val secret = "secret".toByteArray()
		val sealed = keys().seal(secret)
		assertFalse(sealed.toString(Charsets.ISO_8859_1).contains("secret"))
		assertArrayEquals(secret, keys().unseal(sealed))
		assertFalse(sealed.contentEquals(keys().seal(secret)))
	}

	@Test
	fun aChangedSecretAndALostKeyAreInvalidated() {
		val sealed = keys().seal("secret".toByteArray())
		val changed = sealed.clone().also { it[it.lastIndex] = (it.last() + 1).toByte() }
		assertThrows(KeyException.Invalidated::class.java) { keys().unseal(changed) }
		KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.deleteEntry("device")
		assertThrows(KeyException.Invalidated::class.java) { keys().unseal(sealed) }
	}
}
