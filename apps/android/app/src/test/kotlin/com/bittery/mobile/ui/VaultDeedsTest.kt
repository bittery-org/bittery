package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.CreateVaultType
import com.bittery.mobile.core.protocol.GivenAccess
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.TeamRole
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.core.protocol.VaultTextPatch
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.vaults.KeptNotes
import com.bittery.mobile.ui.vaults.VaultDeeds
import com.bittery.mobile.ui.vaults.VaultFormViewModel
import com.bittery.mobile.ui.vaults.VaultLook
import com.bittery.mobile.ui.vaults.strangers
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class VaultDeedsTest {
	private class Server(private val answer: suspend (RuntimeRequest) -> Any) : CoreClient {
		val requests = mutableListOf<RuntimeRequest>()

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> = emptyFlow()

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			requests += request
			return when (val given = answer(request)) {
				is RuntimeErrorCode -> RuntimeOutcome.Failed(RuntimeError(given, ""))
				else -> RuntimeOutcome.Succeeded(given as RuntimeResponse)
			}
		}
	}

	private class Phone : KeptNotes {
		private val kept = mutableMapOf<String, Set<String>>()

		override fun read(accountId: String) = kept[accountId].orEmpty()

		override fun write(accountId: String, notes: Set<String>) {
			kept[accountId] = notes
		}
	}

	private val messages = Messages().apply { open = setOf("lena") }
	private val phone = Phone()

	private fun TestScope.deeds(server: Server) = VaultDeeds(server, backgroundScope, messages, PlainWords, phone)

	private fun member(id: String, role: VaultRole = VaultRole.Member) =
		VaultMemberProjection(userId = id, name = "$id Brandt", email = "$id@brandt.example", role = role, isYou = id == "Lena")

	private fun vault(vararg members: VaultMemberProjection, isKeyDue: Boolean = false) =
		VaultProjection(
			vaultId = "familie",
			name = "Familie",
			color = VaultColor.Ochre,
			icon = "heart",
			vaultType = VaultProjectionType.Team,
			role = VaultRole.Owner,
			keyRotationDue = isKeyDue,
			members = members.toList(),
		)

	private val mila = TeamPageMember(userId = "Mila", name = "Mila Brandt", email = "mila@brandt.example", role = TeamRole.Member, joinedAt = "", waitingVaults = emptyList(), canBeLocked = false)

	@Test
	fun `a new Vault is there at once, and whoever shall see it gets it afterwards`() =
		runTest(UnconfinedTestDispatcher()) {
			val sent = CompletableDeferred<Unit>()
			val server = Server { request ->
				when (request) {
					is RuntimeRequest.CreateVault -> RuntimeResponse.VaultCreationAccepted(operationId = "", replicaRevision = "1", vaultId = "reisen")
					is RuntimeRequest.GiveAccess -> {
						sent.await()
						RuntimeResponse.AccessGiven(listOf(GivenAccess(refused = null, userId = "Mila", vaultId = "reisen")))
					}
					else -> error("not asked here")
				}
			}
			val vaultId = deeds(server).make("lena", VaultLook("Reisen", "plane", VaultColor.Teal), people = listOf(mila))
			assertEquals("reisen", vaultId)
			assertEquals(CreateVaultType.Shared, (server.requests.first() as RuntimeRequest.CreateVault).vaultType)
			assertNull(messages.shown)
			sent.complete(Unit)
			assertEquals("${R.string.access_given_one}: Mila, Reisen", messages.shown?.text)
		}

	@Test
	fun `only what somebody changed is sent`() =
		runTest(UnconfinedTestDispatcher()) {
			val server = Server { RuntimeResponse.VaultUpdateAccepted(operationId = "", replicaRevision = "1", vaultId = "familie") }
			val deeds = deeds(server)
			deeds.change("lena", vault(), VaultLook("Familie", "heart", VaultColor.Ochre), picture = null, isPictureGone = false)
			assertTrue(server.requests.isEmpty())
			deeds.change("lena", vault(), VaultLook("Familie", "house", VaultColor.Ochre, "FAM"), picture = null, isPictureGone = false)
			val sent = server.requests.single() as RuntimeRequest.UpdateVault
			assertEquals(listOf(null, null), listOf(sent.name, sent.color))
			assertEquals(VaultTextPatch.Set("house") to VaultTextPatch.Set("FAM"), sent.icon to sent.shortForm)
		}

	@Test
	fun `whoever is not confirmed is shown before they get the new key`() =
		runTest(UnconfinedTestDispatcher()) {
			var answer: Any = RuntimeErrorCode.VaultMembersChanged
			val mila = member("Mila").copy(isUnconfirmed = true)
			val now = vault(member("Lena"), member("Jonas"), mila, isKeyDue = true)
			val server = Server { answer }
			var looks = 0
			val deeds = deeds(server)
			deeds.replaceKey("lena", now) { looks++ }
			assertEquals(1, looks)
			assertEquals(listOf(mila), now.strangers)
			assertTrue("without a new key to come nobody is asked", now.copy(keyRotationDue = false).strangers.isEmpty())
			answer = RuntimeResponse.VaultMembersConfirmed(accountId = "lena", vaultId = "familie")
			deeds.confirmMembers("lena", now, now.strangers)
			assertEquals(listOf("Mila"), (server.requests.last() as RuntimeRequest.ConfirmVaultMembers).userIds)
			answer = RuntimeResponse.VaultKeyReplaced("familie")
			deeds.replaceKey("lena", now) { looks++ }
			assertEquals("${R.string.vault_key_notice_toast_replaced}", messages.shown?.text)
			assertEquals(1, looks)
		}

	@Test
	fun `nothing is left behind with an old key before somebody has said so`() =
		runTest(UnconfinedTestDispatcher()) {
			val server = Server { request ->
				if ((request as RuntimeRequest.ReplaceVaultKey).acceptedUnreadable == 2L) RuntimeResponse.VaultKeyReplaced("familie") else RuntimeResponse.VaultKeyLeavesUnreadable(count = 2, vaultId = "familie")
			}
			val deeds = deeds(server)
			deeds.replaceKey("lena", vault(isKeyDue = true)) {}
			deeds.unreadable?.answer(false)
			assertNull(deeds.unreadable)
			assertEquals(1, server.requests.size)
			deeds.replaceKey("lena", vault(isKeyDue = true)) {}
			assertEquals(2, deeds.unreadable?.count)
			deeds.unreadable?.answer(true)
			assertEquals("${R.string.vault_key_notice_toast_replaced}", messages.shown?.text)
		}

	@Test
	fun `a form for a Vault knows whether somebody has written in it`() =
		runTest(UnconfinedTestDispatcher()) {
			Dispatchers.setMain(UnconfinedTestDispatcher())
			val core = Server { RuntimeResponse.VaultIconSuggested("plane") }
			fun form(vault: VaultProjection?) = VaultFormViewModel(core, deeds(core), "lena", vault, MutableStateFlow(null), team = null)
			val new = form(null)
			assertFalse(new.isChanged)
			new.name.setTextAndPlaceCursorAtEnd("Urlaub")
			assertTrue(new.isChanged)
			new.name.setTextAndPlaceCursorAtEnd("")
			assertFalse("the sign was Bittery's idea", new.isChanged)
			val old = form(vault())
			assertFalse(old.isChanged)
			old.color = VaultColor.Teal
			assertTrue(old.isChanged)
			old.color = VaultColor.Ochre
			old.chooseIcon("plane")
			assertTrue(old.isChanged)
			Dispatchers.resetMain()
		}

	@Test
	fun `whoever deletes a Vault reads what goes, also from the Trash`() =
		runTest(UnconfinedTestDispatcher()) {
			suspend fun said(items: Long, trashed: Long, vararg members: VaultMemberProjection) =
				deeds(Server { RuntimeResponse.VaultItemsCounted(items = items, trashed = trashed) }).whatGoesWith("lena", vault(*members))?.words
			fun word(text: Int, vararg parts: Any) = PlainWords.get(text, *parts)
			assertEquals(word(R.string.vault_delete_empty) + ".", said(0, 0))
			assertEquals(word(R.string.vault_delete_only_trash_one) + ".", said(0, 1))
			assertEquals(word(R.string.vault_delete_only_trash, 3) + ".", said(0, 3))
			assertEquals(word(R.string.vault_delete_with_trash, 5, 3) + ".", said(2, 3))
			assertEquals(word(R.string.vault_delete_one) + ".", said(1, 0))
			assertEquals(word(R.string.vault_delete_for_all, word(R.string.vault_delete_many, 2), 2), said(2, 0, member("Lena"), member("Jonas")))
			assertNull(deeds(Server { RuntimeErrorCode.StorageUnavailable }).whatGoesWith("lena", vault()))
		}

	@Test
	fun `with more in a Vault by now the person is asked again`() =
		runTest(UnconfinedTestDispatcher()) {
			var isMore = true
			val server = Server { request ->
				when {
					request is RuntimeRequest.CountVaultItems -> RuntimeResponse.VaultItemsCounted(items = 2, trashed = 3)
					isMore -> RuntimeErrorCode.VaultHasChanged
					else -> RuntimeResponse.VaultDeletionAccepted("operation", "1", "familie")
				}
			}
			val deeds = deeds(server)
			val goes = deeds.whatGoesWith("lena", vault())!!
			val said = mutableListOf<String>()
			deeds.delete("lena", vault(), goes, onRefused = { said += "again" }) { said += "gone" }
			isMore = false
			deeds.delete("lena", vault(), goes, onRefused = { said += "again" }) { said += "gone" }
			assertEquals(listOf("again", "gone"), said)
			val sent = server.requests.filterIsInstance<RuntimeRequest.DeleteVault>()
			assertEquals(listOf(2L to 3L, 2L to 3L), sent.map { it.items to it.trashed })
		}
}
