package com.bittery.mobile.ui.root

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.ui.NavDisplay
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.ui.components.LoadingRows
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.items.Filters
import com.bittery.mobile.ui.items.PlaceFrame
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.appGround
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

/** Everything behind the gate: the place that is open, and the bar below it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MainScreen(account: AccountStatus, places: NavBackStack<NavKey>) {
	Box(Modifier.fillMaxSize().appGround(look)) {
		NavDisplay(
			places,
			entryProvider =
				entryProvider {
					entry<Place.Items> {
						PlaceFrame(account) {
							Filters()
							LoadingRows(Modifier.padding(start = 16.dp, top = 36.dp, end = 16.dp).surface(Shapes.box, look.paper, look.shadowPaper))
						}
					}
					entry<Place.Security> { PlaceFrame(account) {} }
					entry<Place.Team> { PlaceFrame(account) {} }
				},
		)
		// Whoever writes needs the room.
		if (!WindowInsets.isImeVisible) Dock(places, Modifier.align(Alignment.BottomCenter))
	}
}

@Composable
private fun Dock(places: NavBackStack<NavKey>, modifier: Modifier = Modifier) {
	val page = look.page
	Row(
		modifier
			.fillMaxWidth()
			// The list runs out into the ground.
			.background(Brush.verticalGradient(0f to page.copy(alpha = 0f), 0.35f to page))
			.navigationBarsPadding()
			.padding(start = 16.dp, top = 36.dp, end = 16.dp, bottom = 12.dp),
		Arrangement.spacedBy(10.dp),
	) {
		Row(
			Modifier.weight(1f)
				.heightIn(min = 60.dp)
				.surface(Shapes.round, look.lift, look.shadowFloat)
				.padding(4.dp)
				.selectableGroup(),
		) {
			for (main in MainPlace.entries)
				DockPlace(main, isHere = places.last() == main.place, Modifier.weight(1f)) { places.goTo(main) }
		}
		val label = stringResource(R.string.item_new)
		Box(
			Modifier.size(60.dp)
				.surface(Shapes.round, look.lift, look.shadowFloat)
				.clip(Shapes.round)
				.clickable(role = Role.Button) {}
				.semantics { contentDescription = label },
			Alignment.Center,
		) {
			Sign(R.drawable.lucide_plus, size = 24.dp)
		}
	}
}

@Composable
private fun DockPlace(place: MainPlace, isHere: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
	val ink = if (isHere) look.ink else look.inkQuiet
	Column(
		modifier
			.clip(Shapes.round)
			.background(if (isHere) look.quiet else Color.Transparent)
			.selectable(isHere, role = Role.Tab, onClick = onClick)
			.heightIn(min = 52.dp),
		Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
		Alignment.CenterHorizontally,
	) {
		Sign(place.sign, size = 24.dp, tint = ink)
		Text(stringResource(place.label), color = ink, maxLines = 1, style = dockWord())
	}
}

/** Three words share one line on every phone, so they grow with the text of the phone only as far as they fit. */
@Composable
private fun dockWord(): TextStyle {
	val scale = LocalDensity.current.fontScale
	return Type.tiny.medium.copy(fontSize = Type.tiny.fontSize * (minOf(scale, 1.2f) / scale), lineHeight = 1.2.em)
}
