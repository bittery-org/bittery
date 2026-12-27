package com.bittery.mobile.ui

import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import com.bittery.mobile.ui.root.MainPlace
import com.bittery.mobile.ui.root.Place
import com.bittery.mobile.ui.root.closesItemForm
import com.bittery.mobile.ui.root.endsSearch
import com.bittery.mobile.ui.root.goBack
import com.bittery.mobile.ui.root.goOnWriting
import com.bittery.mobile.ui.root.goTo
import com.bittery.mobile.ui.root.open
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
	fun `the form that somebody was in opens again, and one of an Item that is gone becomes a new one`() {
		val places = NavBackStack<NavKey>(Place.Items)
		places.goOnWriting("bank", "home")
		places.goOnWriting("bank", "home")
		assertEquals(listOf(Place.Items, Place.EditItem("bank")), places.toList())
		places.goOnWriting(null, "home")
		assertEquals(listOf(Place.Items, Place.NewItem("home")), places.toList())
		places.goTo(MainPlace.Team)
		places.open(Place.Invite)
		places.goOnWriting("bank", "home")
		assertEquals("another form is never taken away", listOf(Place.Items, Place.Team, Place.Invite), places.toList())
	}

	@Test
	fun `a new Item that is saved has no form for a new one any more, and going back from its own leads to it`() {
		val places = NavBackStack<NavKey>(Place.Items, Place.NewItem("home"))
		places.goOnWriting("passport", null)
		assertEquals(listOf(Place.Items, Place.Item("passport"), Place.EditItem("passport")), places.toList())
	}

	@Test
	fun `every way out of a form lets go of what Core has kept of it`() {
		val form = listOf(Place.Items, Place.Item("bank"), Place.EditItem("bank"))
		assertTrue(form.dropLast(1).closesItemForm(form))
		assertTrue(listOf<NavKey>(Place.Items, Place.Team).closesItemForm(form))
		assertTrue(listOf(Place.Items, Place.Item("new")).closesItemForm(listOf(Place.Items, Place.NewItem(null))))
		assertFalse("it goes on as something new", listOf(Place.Items, Place.NewItem(null)).closesItemForm(form))
		assertFalse("nobody was writing", listOf<NavKey>(Place.Items).closesItemForm(listOf(Place.Items, Place.Item("bank"))))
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

	@Test
	fun `whoever goes back twice at once still has the Items`() {
		val places = NavBackStack<NavKey>(Place.Items, Place.Item("bank"))
		repeat(2) { places.goBack() }
		assertEquals(listOf<NavKey>(Place.Items), places.toList())
	}
}
