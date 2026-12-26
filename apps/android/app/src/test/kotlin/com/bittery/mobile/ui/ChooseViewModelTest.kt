package com.bittery.mobile.ui

import com.bittery.mobile.autofill.Asking
import com.bittery.mobile.autofill.FieldUse
import com.bittery.mobile.autofill.LoginDesk
import com.bittery.mobile.autofill.Typed
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.FilledValue
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.LoginForPage
import com.bittery.mobile.core.protocol.LoginsForPage
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.PageValue
import com.bittery.mobile.core.protocol.PhoneApp
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.WhatToSave
import com.bittery.mobile.ui.filling.ChooseViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ChooseViewModelTest {
	private val asked = mutableListOf<RuntimeRequest>()
	private var filled: Map<FieldUse, String>? = null
	private var isAtHome = false
	private val app = Asking.App(PhoneApp(listOf("ab".repeat(32)), "example.game"), "The game")
	private val fitting =
		LoginForPage("lena", "https://shop.example", canAddAddress = true, isExact = true, itemId = "shop", losesEncryption = false, otherPeople = 0, title = "Shop", userName = "lena", vaultId = "home", vaultName = "Home")
	private val core =
		object : CoreClient {
			override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
				asked += request
				return RuntimeOutcome.Succeeded(
					when (request) {
						is RuntimeRequest.FindLogins, is RuntimeRequest.FindLoginsForApp -> RuntimeResponse.LoginsFound(if (isAtHome) LoginsForPage(isPortOpen = true, logins = emptyList(), sameHost = listOf(fitting)) else LoginsForPage(logins = listOf(fitting)))
						is RuntimeRequest.FillIn, is RuntimeRequest.FillInApp -> RuntimeResponse.FilledIn(hasMore = false, values = listOf(FilledValue("secret", PageValue.Password)))
						is RuntimeRequest.SetLoginAddress -> RuntimeResponse.Accepted(itemId = request.itemId, operationId = "one", replicaRevision = "2")
						is RuntimeRequest.RememberLoginApp -> RuntimeResponse.Noted
						is RuntimeRequest.FindWhatToSaveForApp -> RuntimeResponse.WhatToSaveAnswer(WhatToSave.Nothing)
						else -> error("not asked here: $request")
					},
				)
			}

			override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()
		}

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun choosing(asking: Asking) = ChooseViewModel(LoginDesk(core), asking, setOf(FieldUse.Password)) { filled = it }

	private fun item(itemId: String) = ListedItem(category = ItemCategory.Login, favorite = false, itemId = itemId, status = ItemProjectionStatus.Authoritative, steps = emptyList(), title = itemId, vaultId = "home")

	@Test
	fun `a login that belongs there is filled in at once, also when it is found in the list`() {
		choosing(app).pick("lena", item("shop"))
		assertEquals(mapOf(FieldUse.Password to "secret"), filled)
		assertEquals(false, asked.filterIsInstance<RuntimeRequest.FillInApp>().single().isForeign)
	}

	@Test
	fun `any other one only after somebody has seen both, and next time only after another yes`() {
		val model = choosing(app)
		model.pick("lena", item("bank"))
		assertNull(filled)
		assertTrue(asked.none { it is RuntimeRequest.FillInApp })
		model.fill(checkNotNull(model.picked))
		assertEquals(true, asked.filterIsInstance<RuntimeRequest.FillInApp>().single().isForeign)
		assertTrue(asked.none { it is RuntimeRequest.RememberLoginApp })
		model.pick("lena", item("bank"))
		model.isRemembered = true
		model.fill(checkNotNull(model.picked))
		assertEquals("bank", asked.filterIsInstance<RuntimeRequest.RememberLoginApp>().single().itemId)
	}

	@Test
	fun `nothing belongs to a page in an app, and nobody can say next time too`() {
		val page = Asking.Page("https://shop.example", "example.game", "The game")
		val model = choosing(page)
		assertEquals(emptyList<LoginForPage>(), model.fitting)
		model.pick("lena", item("shop"))
		assertNull("somebody has to see what the page says and who shows it", filled)
		model.isRemembered = true
		model.fill(checkNotNull(model.picked))
		assertEquals(mapOf(FieldUse.Password to "secret"), filled)
		val asked = asked.single() as RuntimeRequest.FillInApp
		assertEquals(true to PhoneApp(emptyList(), "example.game"), asked.isForeign to asked.app)
	}

	@Test
	fun `what somebody typed into a page in an app takes the place of nothing`() = runBlocking {
		LoginDesk(core).whatToSave(Typed(Asking.Page("https://shop.example", "example.game", "The game"), "lena", "new"), accountId = null)
		assertEquals(emptyList<String>(), (asked.single() as RuntimeRequest.FindWhatToSaveForApp).app.certificates)
	}

	@Test
	fun `a service at home is filled in only after somebody has compared the address`() {
		isAtHome = true
		val model = choosing(Asking.Website("https://nas.home"))
		assertEquals(emptyList<LoginForPage>(), model.fitting)
		model.pick(model.sameHost.single())
		assertNull(filled)
		model.fill(checkNotNull(model.picked))
		assertEquals(true, asked.filterIsInstance<RuntimeRequest.FillIn>().single().isForeign)
	}

	@Test
	fun `without encryption somebody has to see that first`() {
		val model = choosing(Asking.Website("http://shop.example"))
		model.pick(fitting)
		assertNull(filled)
		model.fill(checkNotNull(model.picked))
		assertEquals(mapOf(FieldUse.Password to "secret"), filled)
	}
}
