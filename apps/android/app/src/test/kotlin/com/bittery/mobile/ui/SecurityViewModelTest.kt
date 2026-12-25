package com.bittery.mobile.ui

import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.FormerMember
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.LeakProgress
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.MadePassword
import com.bittery.mobile.core.protocol.NewPassword
import com.bittery.mobile.core.protocol.NewPasswordStrength
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.PasswordGroup
import com.bittery.mobile.core.protocol.PasswordProblem
import com.bittery.mobile.core.protocol.PasswordReportProjection
import com.bittery.mobile.core.protocol.Protects
import com.bittery.mobile.core.protocol.ReportedPassword
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.SeenPassword
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.security.NewPasswordViewModel
import com.bittery.mobile.ui.security.SecurityViewModel
import com.bittery.mobile.ui.security.SeenKind
import com.bittery.mobile.ui.security.alike
import com.bittery.mobile.ui.security.seenBy
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.map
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
class SecurityViewModelTest {
	private fun password(id: String, protects: Protects? = null, sameAs: String? = null, since: String = "2023-05-01T10:00:00Z") =
		ReportedPassword(
			item = ListedItem(category = ItemCategory.Login, favorite = false, itemId = id, status = ItemProjectionStatus.Authoritative, steps = emptyList(), title = id, vaultId = "private"),
			length = 6,
			protects = protects,
			sameAs = sameAs,
			since = since,
		)

	private val shop = password("shop", sameAs = "shop")
	private val forum = password("forum", sameAs = "shop")
	private val bank = password("bank", Protects.Money)
	private val oskar = FormerMember(handled = 1, name = "Oskar Reuter", passwords = listOf("bank", "forum", "wiki").map { SeenPassword(it) }, userId = "oskar", vaults = emptyList())
	private val report =
		PasswordReportProjection(
			accountId = "lena",
			formerMembers = listOf(oskar),
			groups = listOf(PasswordGroup(isAlsoWeak = false, passwords = listOf(shop, forum), problem = PasswordProblem.Reused)),
			isRated = true,
			leaks = LeakProgress(isOn = false, unchecked = 0),
			seen = listOf(bank, forum, password("wiki")),
			toChange = 1,
			total = 9,
		)
	private val shown = MutableStateFlow(report)
	private val requests = mutableListOf<RuntimeRequest>()

	/** What Core remembers on this phone. */
	private var made: MadePassword? = null
	private val core =
		object : CoreClient {
			override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
				requests += request
				return RuntimeOutcome.Succeeded(
					when (request) {
						is RuntimeRequest.NoteMadePassword -> {
							made = MadePassword(request.password, "2026-12-25T10:00:00Z", request.waitsFor)
							RuntimeResponse.Noted
						}
						is RuntimeRequest.ReadMadePasswords -> RuntimeResponse.MadePasswords(listOfNotNull(made))
						is RuntimeRequest.MakePassword -> RuntimeResponse.PasswordMade(NewPassword("ganz-Neu-7", request.recipe, NewPasswordStrength.Strong))
						is RuntimeRequest.SetLoginPassword -> RuntimeResponse.Accepted(itemId = request.itemId, operationId = "one", replicaRevision = "2")
						else -> error("not asked here: $request")
					},
				)
			}

			override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = shown.map { RuntimeProjection.PasswordReport(it) }
		}
	private val messages = Messages().apply { open = setOf("lena") }
	private val security by lazy { SecurityViewModel(core, "lena", messages, PlainWords) }

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	@Test
	fun `a new password that was taken along waits, and one that nobody took is gone`() {
		NewPasswordViewModel(security, "shop").make()
		assertEquals("another page begins anew", 1, NewPasswordViewModel(security, "shop").step)
		val page = NewPasswordViewModel(security, "shop")
		page.make()
		assertEquals(2, page.step)
		page.noteTaken()
		val later = NewPasswordViewModel(security, "shop")
		assertEquals(3, later.step)
		assertEquals("ganz-Neu-7", later.password)
		val afterALock = SecurityViewModel(core, "lena", messages, PlainWords)
		assertEquals(3, NewPasswordViewModel(afterALock, "shop").step)
		// Somebody has changed it on another device meanwhile.
		made = made?.copy(waitsFor = null)
		shown.value = report.copy(groups = listOf(report.groups.single().copy(passwords = listOf(password("shop", since = "2026-12-24T10:00:00Z"), forum))))
		assertNull(NewPasswordViewModel(security, "shop").password)
	}

	@Test
	fun `saving says which Item still has the old password`() {
		var isSaved = false
		val page = NewPasswordViewModel(security, "shop")
		page.make()
		page.noteTaken()
		page.save(report.alike(shop)) { isSaved = true }
		assertTrue(isSaved)
		assertEquals("ganz-Neu-7", requests.filterIsInstance<RuntimeRequest.SetLoginPassword>().single().password)
		assertTrue(messages.shown?.text.orEmpty().contains("forum"))
		assertNull(security.waitingFor(shop))
	}

	@Test
	fun `what somebody could see stands under what it opens, and the rest can wait`() {
		val groups = report.seenBy(oskar, emptyList()).mapValues { (_, passwords) -> passwords.map { it.item.itemId } }
		assertEquals(mapOf(SeenKind.Money to listOf("bank"), SeenKind.Unsafe to listOf("forum"), SeenKind.Rest to listOf("wiki")), groups)
	}
}
