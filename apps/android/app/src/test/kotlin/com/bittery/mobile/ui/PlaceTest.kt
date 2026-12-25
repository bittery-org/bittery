package com.bittery.mobile.ui

import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import com.bittery.mobile.ui.root.MainPlace
import com.bittery.mobile.ui.root.Place
import com.bittery.mobile.ui.root.endsSearch
import com.bittery.mobile.ui.root.goTo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PlaceTest {
	@Test
	fun `a page that opens ends the search, and an Item or a form keeps it for the way back`() {
		val found = listOf<NavKey>(Place.Items)
		for (page in listOf(Place.Links, Place.Trash, Place.Settings, Place.Team, Place.Former("jonas"))) assertTrue((found + page).endsSearch(found))
		for (page in listOf(Place.Item("bank"), Place.NewItem(null), Place.Person("jonas"))) {
			assertFalse((found + page).endsSearch(found))
			assertFalse(found.endsSearch(found + page))
		}
	}

	@Test
	fun `going back from any place ends at the Items`() {
		val places = NavBackStack<NavKey>(Place.Items)
		places.goTo(MainPlace.Team)
		places.goTo(MainPlace.Security)
		assertEquals(listOf(Place.Items, Place.Security), places.toList())
		places.goTo(MainPlace.Items)
		assertEquals(listOf<NavKey>(Place.Items), places.toList())
	}
}
