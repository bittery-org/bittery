package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageData
import com.bittery.mobile.core.protocol.TeamPageDetails
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.TeamPageRole
import com.bittery.mobile.core.protocol.TeamPageUser
import com.bittery.mobile.core.protocol.TeamRole
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionRole
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.team.InviteViewModel
import com.bittery.mobile.ui.team.TeamViewModel
import com.bittery.mobile.ui.team.wishesIn
import com.bittery.mobile.ui.vaults.KeptNotes
import com.bittery.mobile.ui.vaults.VaultMemory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TeamViewModelTest {
	private fun person(id: String, role: TeamPageRole = TeamPageRole.Member, vararg waiting: String) =
		TeamPageMember(
			userId = id,
			name = "$id Brandt",
			email = "${id.lowercase()}@brandt.example",
			role = role,
			joinedAt = "2026-01-01T10:00:00Z",
			waitingVaults = waiting.map { NamedVaultAccess(name = it, role = VaultRole.Member, vaultId = it) },
			canBeLocked = true,
		)

	private fun vault(id: String, vararg members: String) =
		VaultProjection(
			vaultId = id,
			name = id,
			color = VaultColor.Ochre,
			vaultType = VaultProjectionType.Team,
			role = VaultProjectionRole.Owner,
			keyRotationDue = false,
			members = members.map { VaultMemberProjection(userId = it, name = it, email = "", role = VaultProjectionRole.Member, isYou = it == "Lena") },
		)

	private val team = TeamPageDetails("", "team", null, null, "2", "Familie Brandt", "Lena", "Lena Brandt", "", TeamPageRole.Owner, 0)
	private var members = listOf(person("Lena", TeamPageRole.Owner), person("Mila", waiting = arrayOf("Familie", "Urlaub")))
	private val asked = mutableListOf<RuntimeRequest>()
	private var answer: Any = RuntimeErrorCode.ConnectionRequired

	private val core =
		object : CoreClient {
			override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()

			override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
				if (request is RuntimeRequest.ReadTeamPage)
					return RuntimeOutcome.Succeeded(RuntimeResponse.TeamPage(TeamPageData(emptyList(), emptyList(), members, team, TeamPageUser("lena@brandt.example", "Lena", "Lena Brandt"))))
				asked += request
				return when (val given = answer) {
					is RuntimeErrorCode -> RuntimeOutcome.Failed(RuntimeError(given, ""))
					else -> RuntimeOutcome.Succeeded(given as RuntimeResponse)
				}
			}
		}

	private val messages = Messages().apply { open = setOf("lena") }
	private val memory =
		VaultMemory(
			object : KeptNotes {
				override fun read(accountId: String) = emptySet<String>()

				override fun write(accountId: String, notes: Set<String>) = Unit
			},
			"lena",
		)

	@Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

	@After fun tearDown() = Dispatchers.resetMain()

	private fun open() = TeamViewModel(core, "lena", messages, PlainWords, memory).apply { load() }

	@Test
	fun `somebody waits only for what they do not have and this person sees`() {
		val mila = members.last()
		assertEquals(listOf("Familie", "Urlaub"), mila.wishesIn(listOf(vault("Familie", "Lena"), vault("Urlaub", "Lena"))).map { it.name })
		assertEquals("one arrived, and Travel mode hides the other", emptyList<Any>(), mila.wishesIn(listOf(vault("Familie", "Lena", "Mila"))))
	}

	@Test
	fun `whoever is removed goes from the list, and a new face is remembered for the next key`() {
		val model = open()
		val familie = vault("Familie", "Lena", "Mila")
		answer = RuntimeResponse.MemberRemoved(membersChanged = true, vaultIdsDue = listOf("Familie"), vaultsDueForOthers = 0)
		var isDone = false
		val mila = members.last()
		members = members.take(1)
		model.remove(mila, isLocked = true, listOf(familie, vault("Urlaub", "Lena", "Mila"))) { isDone = it }
		assertTrue(isDone)
		assertEquals(emptyList<Any>(), model.others)
		assertTrue((asked.single() as RuntimeRequest.RemoveTeamMember).lockAccount)
		assertEquals("${R.string.person_removed_locked}: Mila. ${R.string.person_removed_strangers}", messages.shown?.text)
		val now = vault("Familie", "Lena", "Oskar").copy(keyRotationDue = true)
		assertEquals(listOf("Oskar"), memory.strangersIn(now).map { it.userId })
	}

	@Test
	fun `an Invitation has a link only when the Server says so`() =
		runTest(UnconfinedTestDispatcher()) {
			val model = InviteViewModel(open())
			model.email.setTextAndPlaceCursorAtEnd("Karla")
			model.send()
			assertTrue(model.isEmailWrong && asked.isEmpty())
			model.email.setTextAndPlaceCursorAtEnd(" Tante.Karla@example.org ")
			model.isAdmin = true
			answer = RuntimeErrorCode.AuthenticationUnavailable
			model.send()
			assertEquals("${R.string.invite_refused}", messages.shown?.text)
			answer = RuntimeResponse.TeamInvitationUncertain
			model.send()
			assertNull(model.link)
			assertEquals("${R.string.invite_uncertain}", messages.shown?.text)
			answer = RuntimeResponse.TeamInvitationCreated("id", "https://bittery.example/invite#token")
			model.send()
			assertEquals("https://bittery.example/invite#token", model.link)
			val sent = asked.last() as RuntimeRequest.CreateTeamInvitation
			assertEquals("tante.karla@example.org" to TeamRole.Admin, sent.email to sent.role)
		}

	@Test
	fun `people are found by name and address`() {
		val model = open()
		assertEquals(listOf("Mila"), model.found("mil").map { it.userId })
		assertEquals(listOf("Lena"), model.found("lena@").map { it.userId })
		assertEquals(emptyList<Any>(), model.found("m"))
	}

	@Test
	fun `a link of an Invitation is not left alone before somebody has copied it`() =
		runTest {
			val model = InviteViewModel(open())
			assertFalse(model.isUncopied)
			answer = RuntimeResponse.TeamInvitationCreated("invitation", "https://bittery.brandt.example/invite#1")
			model.email.setTextAndPlaceCursorAtEnd("jonas@brandt.example")
			model.send()
			assertTrue(model.isUncopied)
			model.markCopied()
			assertFalse(model.isUncopied)
		}
}
