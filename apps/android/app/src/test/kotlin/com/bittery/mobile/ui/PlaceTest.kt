package com.bittery.mobile.ui

import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import com.bittery.mobile.ui.root.MainPlace
import com.bittery.mobile.ui.root.Place
import com.bittery.mobile.ui.root.goTo
import org.junit.Assert.assertEquals
import org.junit.Test

class PlaceTest {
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
