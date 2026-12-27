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

	@Serializable data class Item(val itemId: String) : Place

	/** The form for a new one. It goes into this Vault if somebody was looking at one. */
	@Serializable data class NewItem(val vaultId: String?) : Place

	@Serializable data class EditItem(val itemId: String) : Place

	@Serializable data class ShareItem(val itemId: String) : Place

	@Serializable data class ItemLinks(val itemId: String) : Place

	/** Every change that the Server refused. [wasLeft] says that somebody has tried to save everything again, and some of it needs an answer first. */
	@Serializable data class Unsaved(val wasLeft: Boolean = false) : Place

	@Serializable data object NewVault : Place

	@Serializable data class EditVault(val vaultId: String) : Place

	@Serializable data class Members(val vaultId: String) : Place

	@Serializable data object Security : Place

	/** The three steps to a better password. */
	@Serializable data class NewPassword(val itemId: String) : Place

	/** What somebody could see who has left. */
	@Serializable data class Former(val userId: String) : Place

	@Serializable data object Team : Place

	@Serializable data class Person(val userId: String) : Place

	@Serializable data object Invite : Place

	@Serializable data class InvitationVaults(val invitationId: String) : Place

	/** What the Team is called and how it looks. */
	@Serializable data object TeamLook : Place

	/** The links of all Items. */
	@Serializable data object Links : Place

	@Serializable data object Trash : Place

	@Serializable data object Settings : Place

	/** One setting of the Account. */
	@Serializable data class Setting(val which: AccountSetting) : Place
}

@Serializable
enum class AccountSetting { Person, Password, Kit, Words, Devices, Travel, Delete }

/** A form has the whole screen, so that nothing beside it takes away what somebody writes or makes. */
val NavKey.isForm
	get() =
		when (this) {
			is Place.NewItem, is Place.EditItem, is Place.ShareItem, is Place.ItemLinks, is Place.Unsaved, Place.NewVault, is Place.EditVault, is Place.Members,
			is Place.Person, Place.Invite, is Place.InvitationVaults, Place.TeamLook, is Place.Setting, is Place.NewPassword -> true
			else -> false
		}

/**
 * Whether the search is over on the way from [before] to here. What was found would lie above a page that has just
 * opened. Whoever goes back finds it as it was.
 */
fun List<NavKey>.endsSearch(before: List<NavKey>) = last().let { it !in before && !it.isForm && it !is Place.Item }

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

/** Opens [place] on top, once. Beside a list one Item takes the place of another. */
fun NavBackStack<NavKey>.open(place: Place) {
	if (last() == place) return
	if (place is Place.Item && last() is Place.Item) removeAt(lastIndex)
	add(place)
}

/** One page back. A second touch can come before the page has changed, and the Items have nothing behind them. */
fun NavBackStack<NavKey>.goBack() {
	if (size > 1) removeAt(lastIndex)
}

/** Whether somebody has closed the form of an Item on the way from [before] to here, in whatever way. */
fun List<NavKey>.closesItemForm(before: List<NavKey>) = before.any(NavKey::isItemForm) && none(NavKey::isItemForm)

private val NavKey.isItemForm
	get() = this is Place.NewItem || this is Place.EditItem

/**
 * Bittery locked while somebody was writing about [itemId], or about something new. An Item that is gone has no form any
 * more, and one that is saved is nothing new.
 */
fun NavBackStack<NavKey>.goOnWriting(itemId: String?, vaultId: String?) {
	val here = last()
	if (if (itemId == null) here is Place.NewItem else here == Place.EditItem(itemId)) return
	if (here.isItemForm) removeAt(lastIndex)
	if (here is Place.NewItem && itemId != null) open(Place.Item(itemId))
	if (!last().isForm) add(if (itemId == null) Place.NewItem(vaultId) else Place.EditItem(itemId))
}

private fun NavBackStack<NavKey>.removeRange(from: Int, to: Int) = repeat(to - from) { removeAt(lastIndex) }
