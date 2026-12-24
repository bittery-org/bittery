package com.bittery.mobile.ui.root

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.scene.Scene
import androidx.navigation3.scene.SceneStrategy
import androidx.navigation3.scene.SceneStrategyScope
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.theme.look

/** From this width on, in dp, the open Item stands beside the list. */
const val WIDE = 840

/** How much of a wide screen the list takes. */
const val LIST_SHARE = 0.42f

private val LOGO = 72.dp

private const val PANE = "pane"
val asList = mapOf<String, Any>(PANE to "list")
val asDetail = mapOf<String, Any>(PANE to "detail")

private data class ListAndDetail(
	val list: NavEntry<NavKey>,
	val detail: NavEntry<NavKey>?,
	override val previousEntries: List<NavEntry<NavKey>>,
) : Scene<NavKey> {
	// The same for every Item, so the list stays where it is while another one opens.
	override val key = "list and detail"
	override val entries = listOfNotNull(list, detail)
	override val content: @Composable () -> Unit = {
		Row(Modifier.fillMaxSize()) {
			Box(Modifier.fillMaxWidth(LIST_SHARE)) { list.Content() }
			Box(Modifier.weight(1f).fillMaxHeight(), Alignment.Center) {
				if (detail != null) detail.Content() else Sign(R.drawable.logo_sign, tint = look.quietStrong, size = LOGO)
			}
		}
	}
}

/** On a tablet both are there at once, and on a phone one lies above the other. */
class TwoPanes(private val isWide: Boolean) : SceneStrategy<NavKey> {
	override fun SceneStrategyScope<NavKey>.calculateScene(entries: List<NavEntry<NavKey>>): Scene<NavKey>? {
		if (!isWide) return null
		val top = entries.last()
		val below = entries.getOrNull(entries.lastIndex - 1)
		return when {
			top.metadata[PANE] == "list" -> ListAndDetail(top, null, entries.dropLast(1))
			top.metadata[PANE] == "detail" && below?.metadata?.get(PANE) == "list" -> ListAndDetail(below, top, entries.dropLast(1))
			else -> null
		}
	}
}
