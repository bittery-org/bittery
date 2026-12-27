package com.bittery.mobile.ui

import android.content.Intent
import androidx.activity.compose.setContent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.Modifier
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import com.bittery.mobile.MainActivity
import com.bittery.mobile.ui.components.rememberLeavingPageDecorator
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LeavingPageTest {
	private val tests = InstrumentationRegistry.getInstrumentation()
	private val phone = UiDevice.getInstance(tests)

	@Test
	fun aTapRightAfterGoingBackReachesThePageThatComes() {
		val places = mutableStateListOf("list", "item")
		val seen = places.associateWith { CountDownLatch(1) }
		val tapped = mutableListOf<String>()
		val window = tests.startActivitySync(Intent(tests.targetContext, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
		tests.runOnMainSync {
			window.setContent {
				NavDisplay(places, entryDecorators = listOf(rememberLeavingPageDecorator())) { place ->
					NavEntry(place) {
						Box(Modifier.fillMaxSize().clickable { tapped += place })
						LaunchedEffect(Unit) { seen.getValue(place).countDown() }
					}
				}
			}
		}
		assertTrue(seen.getValue("item").await(10, TimeUnit.SECONDS))

		tests.runOnMainSync { places.removeAt(1) }
		assertTrue(seen.getValue("list").await(10, TimeUnit.SECONDS))
		phone.click(phone.displayWidth / 2, phone.displayHeight / 2)
		tests.waitForIdleSync()

		assertEquals(listOf("list"), tapped)
		tests.runOnMainSync { window.finish() }
	}
}
