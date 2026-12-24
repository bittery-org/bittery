package com.bittery.mobile.core

import android.app.Activity
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import com.bittery.mobile.R
import com.bittery.mobile.core.ffi.KeyException
import java.lang.ref.WeakReference
import javax.crypto.Cipher
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

/** Shows the prompt of the system over whichever Activity somebody looks at. */
class BiometricGate {
	private var activity = WeakReference<Activity>(null)

	/** The Activity that somebody sees now. */
	fun showIn(activity: Activity) {
		this.activity = WeakReference(activity)
	}

	/** Answers with [cipher] once a finger or a face has unlocked its key. */
	suspend fun release(cipher: Cipher, title: String): Cipher =
		withContext(Dispatchers.Main) {
			val activity = activity.get() ?: throw KeyException.Unavailable()
			suspendCancellableCoroutine { waiting ->
				val gone = CancellationSignal()
				// A Lock, or somebody who went elsewhere.
				waiting.invokeOnCancellation { gone.cancel() }
				val executor = activity.mainExecutor
				BiometricPrompt.Builder(activity)
					.setTitle(title)
					.setNegativeButton(activity.getString(R.string.mobile_biometric_use_password), executor) { _, _ ->
						waiting.fail(KeyException.Cancelled())
					}
					.setAllowedAuthenticators(BIOMETRIC_STRONG)
					.setConfirmationRequired(false)
					.build()
					.authenticate(BiometricPrompt.CryptoObject(cipher), gone, executor, Answer(waiting))
			}
		}

	private class Answer(private val waiting: CancellableContinuation<Cipher>) : BiometricPrompt.AuthenticationCallback() {
		override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
			val cipher = result.cryptoObject?.cipher
			if (cipher != null) waiting.resume(cipher) else waiting.fail(KeyException.Failed())
		}

		// A finger that does not fit is no end: the prompt stays and says so itself.
		override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) = waiting.fail(failure(errorCode))

		private fun failure(errorCode: Int) =
			when (errorCode) {
				BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
				BiometricPrompt.BIOMETRIC_ERROR_CANCELED -> KeyException.Cancelled()
				BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT,
				BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT -> KeyException.LockedOut()
				BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT,
				BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE,
				BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS -> KeyException.Unavailable()
				else -> KeyException.Failed()
			}
	}
}

/** The system may say more than once that it is over. */
private fun CancellableContinuation<Cipher>.fail(error: KeyException) {
	if (isActive) resumeWithException(error)
}
