package com.bittery.mobile

import android.app.Application

class BitteryApp : Application() {
	private val lazyGraph = lazy { AppGraph(this) }

	/** Opened by the first Activity. */
	val graph by lazyGraph

	/** A job in the background never opens Core. It only finds what is open already. */
	val openGraph get() = if (lazyGraph.isInitialized()) graph else null
}
