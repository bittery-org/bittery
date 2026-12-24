package com.bittery.mobile

import android.app.Application

class BitteryApp : Application() {
	/** Opened by the first Activity, so that a job in the background never opens Core. */
	val graph by lazy { AppGraph(this) }
}
