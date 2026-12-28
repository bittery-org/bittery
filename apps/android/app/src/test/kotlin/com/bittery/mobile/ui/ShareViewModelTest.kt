package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.CreatedShareLink
import com.bittery.mobile.core.protocol.ErrorCode
import com.bittery.mobile.core.protocol.ItemAuthor
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.OpenItemProjection
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.SecureNoteItemData
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.core.protocol.ShareLinkAccessMode
import com.bittery.mobile.core.protocol.TeamPageProblem
import com.bittery.mobile.ui.sharing.Left
import com.bittery.mobile.ui.sharing.MOST_ADDRESSES
import com.bittery.mobile.ui.sharing.ShareTime
import com.bittery.mobile.ui.sharing.ShareViewModel
import com.bittery.mobile.ui.sharing.addressesIn
import com.bittery.mobile.ui.sharing.leftUntil
import java.time.OffsetDateTime
import java.time.ZoneId
import kotlinx.coroutines.CompletableDeferred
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
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ShareViewModelTest {
	/** Makes a link for everybody but the ones in [refused]. */
	private class Links(private val sendsMail: Boolean = true, private val disabled: Boolean = false) : CoreClient {
		val refused = mutableMapOf<String?, RuntimeErrorCode>()
		val asked = mutableListOf<RuntimeRequest.CreateShare>()

		/** The Server takes its time as long as this is open. */
		var answers = CompletableDeferred(Unit)

		/** The Item, or nothing when somebody has deleted it. */
		val item = MutableStateFlow<OpenedItem?>(null)

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> =
			item.map { RuntimeProjection.OpenItem(OpenItemProjection("lena", it)) }

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome =
			when (request) {
				is RuntimeRequest.FindServer -> RuntimeOutcome.Succeeded(RuntimeResponse.ServerSearched(ServerSearch.Found(sendsMail, request.address)))
				is RuntimeRequest.ListItemShareLinks -> RuntimeOutcome.Succeeded(RuntimeResponse.ItemShareLinks("lena", "https://share", "item", emptyList()))
				is RuntimeRequest.CreateShare -> {
					asked += request
					answers.await()
					val email = request.draft.allowedEmail
					if (disabled) {
						val problem = TeamPageProblem(ErrorCode.ShareLinksDisabled, message = "", requestId = "", retryAfterSeconds = null, retryable = false, status = 403)
						RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.AccessDenied, "", problem))
					} else refused[email]?.let { RuntimeOutcome.Failed(RuntimeError(it, "")) }
						?: RuntimeOutcome.Succeeded(
							RuntimeResponse.ShareLinkCreated("lena", "item", CreatedShareLink("2026-12-31T10:00:00Z", "https://share/#$email")),
						)
				}
				else -> error("not asked here: $request")
			}
	}

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun open(core: Links) = ShareViewModel(core, "lena", "item", "https://bittery.brandt.example")

	@Test
	fun `everybody gets a link of their own, and one that did not work can be tried again`() {
		val core = Links().apply { refused["mila@example.org"] = RuntimeErrorCode.RetryableTransport }
		val model = open(core)
		model.isForPeople = true
		model.address.setTextAndPlaceCursorAtEnd("Lisa Ohm <Lisa@example.org>, mila@example.org, Jonas")
		model.create()
		assertEquals("a name alone is no address, so somebody has to look", R.string.form_problem_email, model.addressProblem)
		assertTrue(core.asked.isEmpty())
		model.address.setTextAndPlaceCursorAtEnd("jonas@example.org")
		model.create()
		assertEquals(listOf("lisa@example.org", "mila@example.org", "jonas@example.org"), model.links.map { it.email })
		assertEquals(listOf(true, false, true), model.links.map { it.url != null })
		assertTrue(core.asked.all { it.draft.accessMode == ShareLinkAccessMode.EmailRestricted })
		core.refused.clear()
		model.retry("mila@example.org")
		assertTrue(model.links.all { it.url != null })
	}

	/** The same lists as on the Web and on iOS. */
	@Test
	fun `a list becomes one address after the other`() {
		fun taken(list: String) = open(Links()).run {
			address.setTextAndPlaceCursorAtEnd(list)
			takeAddress()
			addresses.toList() to address.text.toString()
		}
		for (list in
			listOf(
				"lisa@example.org, tom@example.org,lisa@example.org",
				"lisa@example.org tom@example.org",
				"lisa@example.org\ntom@example.org\n",
				"Lisa@Example.org; tom@example.org;",
				"Lisa Ohm <lisa@example.org>, Tom Kern <tom@example.org>",
				"\"Ohm, Lisa\" <lisa@example.org>, \"Kern, Tom\" <tom@example.org>",
				"Ohm, Lisa <lisa@example.org>; Kern, Tom <tom@example.org>",
			)) assertEquals(list, listOf("lisa@example.org", "tom@example.org") to "", taken(list))
		assertEquals(listOf("lisa@example.org") to "tom@example, Mila Brandt", taken("lisa@example.org, tom@example, Mila Brandt"))
	}

	/** What is pasted, what is taken, and what stays in the field. Web and iOS have the same table. */
	@Test
	fun `nothing in a list disappears`() {
		val cases =
			listOf(
				Triple("Ada <ada@example.org> Bob <bob@example.org>", listOf("ada@example.org", "bob@example.org"), ""),
				Triple("Ada <ada@example> Bob <bob@example.org>", listOf("bob@example.org"), "ada@example"),
				Triple("tom@example.org Ada <ada@example.org> Mila", listOf("tom@example.org", "ada@example.org"), "Mila"),
				Triple("Ada <>", emptyList(), "Ada <>"),
				Triple("Ada <ada@example.org", emptyList(), "Ada <ada@example.org"),
				Triple("\"tom@example.org\"", listOf("tom@example.org"), ""),
				Triple("\"tom@example.org\" <ada@example.org>", listOf("ada@example.org"), ""),
				Triple("tom@example Ada <ada@example.org>", listOf("ada@example.org"), "tom@example"),
				Triple("\"tom@example.org", listOf("tom@example.org"), ""),
				Triple("\"Kern, Tom\"", emptyList(), "\"Kern, Tom\""),
			)
		for ((pasted, addresses, field) in cases) {
			val (found, rest) = addressesIn(pasted)
			assertEquals(pasted, addresses to field, found to rest.joinToString(", "))
		}
	}

	@Test
	fun `every link holds what was chosen when somebody began, and the page says the same`() {
		val core = Links().apply {
			refused["mila@example.org"] = RuntimeErrorCode.RetryableTransport
			answers = CompletableDeferred()
		}
		val model = open(core)
		model.isForPeople = true
		model.addresses += listOf("lisa@example.org", "mila@example.org")
		model.time = ShareTime.Day
		model.create()
		model.isOnce = true
		model.isNamed = false
		model.time = ShareTime.Month
		core.answers.complete(Unit)
		core.refused.clear()
		model.retry("mila@example.org")
		assertEquals(3, core.asked.size)
		for (link in core.asked) {
			assertFalse(link.draft.isOneTimeUse)
			assertTrue(link.draft.showSenderName)
			assertEquals(ShareTime.Day.expires, link.draft.expiresIn)
		}
		assertEquals(false, model.terms?.isOnce)
	}

	@Test
	fun `disabled links explain why nothing was created`() {
		val model = open(Links(disabled = true))
		model.create()
		assertEquals(R.string.share_admin_disabled, model.problem)
		assertTrue(model.links.isEmpty())
	}

	@Test
	fun `what fails for one reason is not tried for everybody`() {
		val core = Links().apply { refused["a@example.org"] = RuntimeErrorCode.NotApplied }
		val model = open(core)
		model.isForPeople = true
		model.addresses += listOf("a@example.org", "b@example.org")
		model.create()
		assertEquals(1, core.asked.size)
		assertEquals(R.string.share_change_refused, model.problem)
		assertTrue(model.links.isEmpty())
	}

	@Test
	fun `a Server without mail lets nobody choose people, and there is a limit to them`() {
		assertFalse(open(Links(sendsMail = false)).sendsMail)
		val model = open(Links())
		model.address.setTextAndPlaceCursorAtEnd((0..MOST_ADDRESSES).joinToString(" ") { "p$it@example.org" })
		assertFalse(model.takeAddress())
		assertEquals(MOST_ADDRESSES, model.addresses.size)
		assertEquals("p$MOST_ADDRESSES@example.org", model.address.text.toString())
		assertEquals(R.string.share_too_many, model.addressProblem)
		assertNull(model.problem)
	}

	@Test
	fun `the time that is left is said in days once it goes over midnight`() {
		val zone = ZoneId.of("Europe/Berlin")
		val now = OffsetDateTime.parse("2026-12-24T22:30:00+01:00")
		fun left(end: String) = leftUntil(OffsetDateTime.parse(end), now, zone)
		assertEquals(Left.Nothing, left("2026-12-24T22:30:00+01:00"))
		assertEquals(Left.Minutes, left("2026-12-24T22:50:00+01:00"))
		assertEquals(Left.Hours(1), left("2026-12-24T23:29:00+01:00"))
		assertEquals(Left.Tomorrow, left("2026-12-24T23:30:00Z"))
		assertEquals(Left.Days(7), left("2026-12-31T22:30:00+01:00"))
	}

	@Test
	fun `a new link stays on the page when somebody deletes the Item`() {
		val core = Links()
		val listed = ListedItem(category = ItemCategory.SecureNote, favorite = false, itemId = "item", status = ItemProjectionStatus.Authoritative, steps = emptyList(), title = "Safe", vaultId = "home")
		core.item.value = OpenedItem(
				content = ItemProjection(
					accountId = "lena",
					changedBy = ItemAuthor.You,
					createdAt = "",
					data = PublicItemDraft.SecureNote(SecureNoteItemData(title = "Safe", note = "")),
					favorite = false,
					itemId = "item",
					status = listed.status,
					updatedAt = "",
					vaultId = "home",
				),
				listed = listed,
			)
		val model = open(core)
		model.create()
		core.item.value = null
		assertEquals("Safe", model.item.value?.listed?.title)
		assertEquals(1, model.links.size)
	}
}
