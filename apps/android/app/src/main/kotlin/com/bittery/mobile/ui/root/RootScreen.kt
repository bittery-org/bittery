package com.bittery.mobile.ui.root

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.rememberNavBackStack
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.ui.outside.BrokenStorageScreen
import com.bittery.mobile.ui.outside.MessagePage
import com.bittery.mobile.ui.outside.ServerStep
import com.bittery.mobile.ui.outside.UnlockScreen
import com.bittery.mobile.ui.outside.WaitingPage
import com.bittery.mobile.ui.text

/**
 * The gate. Unlocking is no place somebody can go back to, so the places that were open wait behind it and
 * are there again afterwards.
 */
@Composable
fun RootScreen(graph: AppGraph) {
	val model = viewModel { RootViewModel(graph.core, graph.activeAccount) }
	val root by model.root.collectAsStateWithLifecycle()
	val places = rememberNavBackStack(Place.Items)
	val behind = rememberSaveableStateHolder()
	if (root is Root.SignIn)
		LaunchedEffect(Unit) {
			places.clear()
			places.add(Place.Items)
			behind.removeState(BEHIND)
		}
	AnimatedContent(
		root,
		transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(120)) },
		contentKey = { it::class },
		label = "root",
	) { shown ->
		when (shown) {
			Root.Loading -> WaitingPage()
			Root.BrokenStorage -> BrokenStorageScreen(graph.core, onRetry = model::retry)
			is Root.Stopped ->
				MessagePage(
					sign = R.drawable.lucide_triangle_alert,
					title = R.string.outside_stopped_title,
					text = shown.code.text,
				)
			is Root.SignIn -> ServerStep()
			is Root.Unlock -> UnlockScreen(graph.core, shown.account)
			is Root.Main -> behind.SaveableStateProvider(BEHIND) { MainScreen(shown.account, places) }
		}
	}
}

private const val BEHIND = "main"
