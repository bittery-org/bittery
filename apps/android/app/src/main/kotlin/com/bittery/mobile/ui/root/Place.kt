package com.bittery.mobile.ui.root

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import com.bittery.mobile.R
import kotlinx.serialization.Serializable

/** Where somebody can be. It is part of the saved state, so it holds IDs and never what lies behind them. */
@Serializable
sealed interface Place : NavKey {
	@Serializable data object Items : Place

	@Serializable data object Security : Place

	@Serializable data object Team : Place
}

/** The three places of the app, in the bar for the thumb. */
enum class MainPlace(val place: Place, @StringRes val label: Int, @DrawableRes val sign: Int) {
	Items(Place.Items, R.string.items, R.drawable.lucide_key_round),
	Security(Place.Security, R.string.security, R.drawable.lucide_shield),
	Team(Place.Team, R.string.nav_item_team, R.drawable.lucide_users),
}

/** The Items lie below everything else, so going back always ends there. */
fun NavBackStack<NavKey>.goTo(place: MainPlace) {
	removeRange(1, size)
	if (place.place != Place.Items) add(place.place)
}

private fun NavBackStack<NavKey>.removeRange(from: Int, to: Int) = repeat(to - from) { removeAt(lastIndex) }
