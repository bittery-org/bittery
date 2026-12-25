package com.bittery.mobile

import android.os.Bundle
import com.bittery.mobile.ui.root.RootScreen

class MainActivity : PrivateActivity() {
	override fun onCreate(savedInstanceState: Bundle?) {
		super.onCreate(savedInstanceState)
		show { RootScreen(graph) }
	}
}
