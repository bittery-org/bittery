package com.bittery.mobile.autofill

import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TypedLoginsTest {
	private fun typed(password: String) = Typed(Asking.Website("https://shop.example"), "lena", password)

	@Test
	fun `a page that closes late takes only its own question along`() = runTest {
		val logins = TypedLogins(backgroundScope)
		val (first, second) = typed("one") to typed("two")
		logins.keep(first)
		logins.keep(second)
		logins.forget(first)
		assertSame(second, logins.waiting.value)
		logins.forget(second)
		assertNull(logins.waiting.value)
	}

	@Test
	fun `nobody answers, and after three minutes it is gone`() = runTest {
		val logins = TypedLogins(backgroundScope)
		logins.keep(typed("one"))
		advanceTimeBy(3.minutes)
		testScheduler.runCurrent()
		assertNull(logins.waiting.value)
	}
}
