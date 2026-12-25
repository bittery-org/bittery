package com.bittery.mobile.core

import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.os.Build
import com.bittery.mobile.BuildConfig
import com.bittery.mobile.core.ffi.BitteryCore
import com.bittery.mobile.core.ffi.CoreConfig

/** The Runtime of this phone, in a folder that Android leaves out of every backup. */
fun openCore(context: Context, gate: BiometricGate): CoreClient {
	val config = CoreConfig(context.noBackupFilesDir.resolve("bittery").path, BuildConfig.VERSION_NAME, "Android ${Build.VERSION.RELEASE}")
	val keys = AndroidDeviceKeys(context.getSystemService(BiometricManager::class.java), gate)
	return NativeCoreClient {
		CertificateTrust.connect(context)
		BitteryCore.open(config, keys)
	}
}
