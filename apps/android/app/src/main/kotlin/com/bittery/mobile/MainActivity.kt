package com.bittery.mobile

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.bittery.mobile.ui.root.RootScreen
import com.bittery.mobile.ui.theme.BitteryTheme

class MainActivity : ComponentActivity() {
	override fun onCreate(savedInstanceState: Bundle?) {
		enableEdgeToEdge()
		super.onCreate(savedInstanceState)
		val graph = (application as BitteryApp).graph
		setContent { BitteryTheme { RootScreen(graph) } }
	}
}
