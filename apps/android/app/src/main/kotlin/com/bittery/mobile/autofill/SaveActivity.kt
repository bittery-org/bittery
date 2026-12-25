package com.bittery.mobile.autofill

import android.os.Bundle
import android.widget.Toast
import androidx.lifecycle.lifecycleScope
import com.bittery.mobile.PrivateActivity
import com.bittery.mobile.R
import com.bittery.mobile.ui.filling.SaveScreen
import com.bittery.mobile.ui.root.RootScreen
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** Asks where a login goes that somebody typed somewhere else, and what is new about it. */
class SaveActivity : PrivateActivity() {
	override val isOpenedByOthers = true
	override fun onCreate(savedInstanceState: Bundle?) {
		super.onCreate(savedInstanceState)
		val typed = graph.typed.waiting.value ?: return finish()
		lifecycleScope.launch {
			graph.typed.waiting.first { it !== typed }
			finish()
		}
		show {
			RootScreen(graph) { main ->
				SaveScreen(graph, main, typed) { isSaved ->
					if (isSaved) Toast.makeText(this, R.string.mobile_fill_saved, Toast.LENGTH_SHORT).show()
					graph.typed.forget()
				}
			}
		}
	}

	override fun onDestroy() {
		if (isFinishing) graph.typed.forget()
		super.onDestroy()
	}
}
