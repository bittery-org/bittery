package com.bittery.mobile.core

import android.content.Context

/**
 * Lets Rust ask Android which certificates it trusts, also those that somebody installed for a Server of
 * their own. It needs the environment of Java, which the other bindings do not have.
 */
internal object CertificateTrust {
	init {
		System.loadLibrary("bittery_client_native")
	}

	@JvmStatic external fun connect(context: Context)
}
