package com.bittery.mobile.core

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import com.bittery.mobile.core.ffi.BitteryCore
import com.bittery.mobile.core.ffi.CoreConfig
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountDeletionOutcome
import com.bittery.mobile.core.protocol.AccountKeyKind
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.CreateVaultType
import com.bittery.mobile.core.protocol.CredentialChange
import com.bittery.mobile.core.protocol.EditableItemDraft
import com.bittery.mobile.core.protocol.EditableLoginItemData
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemDraftField
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ItemStep
import com.bittery.mobile.core.protocol.NewPasswordStrength
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.PasswordRecipe
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamRole
import com.bittery.mobile.core.protocol.TravelModeCommandResult
import com.bittery.mobile.core.protocol.VaultAccess
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.core.protocol.VaultTextPatch
import com.bittery.mobile.core.protocol.WordLanguage
import com.bittery.mobile.core.protocol.WrittenLine
import com.bittery.mobile.platform.save
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.items.OpenItem
import com.bittery.mobile.ui.items.entry.EntryViewModel
import com.bittery.mobile.ui.items.entry.Line
import com.bittery.mobile.ui.items.entry.Phone
import com.bittery.mobile.ui.items.entry.Saved
import com.bittery.mobile.ui.outside.SignIn
import com.bittery.mobile.ui.root.open
import com.bittery.mobile.ui.text
import java.io.File
import java.util.Locale
import java.util.UUID
import java.util.concurrent.Executors
import javax.crypto.SecretKey
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.produceIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The real Core through the real binding: JSON, threads, freeing, and the prompt that Kotlin shows. */
@OptIn(ExperimentalCoroutinesApi::class)
class RealCoreTest {
	@get:Rule val folder = TemporaryFolder()

	private val keys = TestKeys()

	private val main = Executors.newSingleThreadExecutor().asCoroutineDispatcher()

	@Before fun setUp() = Dispatchers.setMain(main)

	@After
	fun tearDown() {
		Dispatchers.resetMain()
		main.close()
	}

	private suspend fun open(directory: File = folder.root, keys: TestKeys = this.keys) =
		BitteryCore.open(CoreConfig(directory.path, "1.0.0"), keys)

	private fun client() = NativeCoreClient { open() }

	private val status = ObservationRequest.RuntimeStatus(accountId = null)

	private fun test(body: suspend () -> Unit) = runBlocking { withTimeout(120.seconds) { body() } }

	@Test
	fun `a new Device has no Account, and nobody answers at a closed door`() = test {
		val core = client()
		val shown = core.observe(status).first() as RuntimeProjection.RuntimeStatus
		assertEquals(emptyList<Any>(), shown.value.accounts)
		val outcome =
			core.request(
				RuntimeRequest.SignIn("lena@brandt.example", false, "correct horse battery", SECRET_KEY, "http://127.0.0.1:1"),
			)
		assertEquals(RuntimeErrorCode.ConnectionRequired, (outcome as RuntimeOutcome.Failed).value.code)
		core.shutdown()
	}

	@Test
	fun `databases that cannot be read are told, and a reset opens empty ones`() = test {
		File(folder.root, "replica.sqlite").writeText("not a database")
		val core = client()
		val failure = runCatching { core.observe(status).first() }.exceptionOrNull() as CoreFailure
		assertEquals(RuntimeErrorCode.StorageUnavailable, failure.code)
		assertTrue(core.request(RuntimeRequest.InspectLocalData) is RuntimeOutcome.Succeeded)
		assertTrue(core.request(RuntimeRequest.ResetLocalData) is RuntimeOutcome.Succeeded)
		assertTrue(core.observe(status).first() is RuntimeProjection.RuntimeStatus)
		core.shutdown()
	}

	@Test
	fun `many can come and go, and each of them hears something`() = test {
		val core = client()
		repeat(200) { assertEquals(emptyList<Any>(), (core.observe(status).first() as RuntimeProjection.RuntimeStatus).value.accounts) }
		core.shutdown()
	}

	/** From a new Account to its last trace on this Device. A Server lets only the first person in like this. */
	@Test
	fun `an Account signs up, locks, opens with a finger, comes back after a restart and leaves`() = test {
		val server = System.getenv("BITTERY_TEST_SERVER").orEmpty()
		assumeTrue(server.isNotEmpty())
		lateinit var raw: BitteryCore
		val first = NativeCoreClient { open().also { raw = it } }
		first.observe(status).first()
		val accountId = raw.signUp(server)
		useAnItem(first, raw, accountId, server)
		useAVault(first, accountId)
		renameWhatWasImported(first, raw, accountId)
		liveThroughAnAccount(first, accountId, server)
		first.shutdown()

		// Another process of the same phone.
		val core = client()
		coroutineScope {
			val shown = core.observe(status).produceIn(this)
			shown.until { it.singleOrNull()?.access == AccountAccessState.Locked }

			keys.finger = TestKeys.Finger.Slips
			assertFalse(core.touch(accountId))
			keys.finger = TestKeys.Finger.Fits
			assertTrue(core.touch(accountId))
			shown.until { it.singleOrNull()?.access == AccountAccessState.Unlocked }
			repeat(2) { assertEquals("Bittery entsperren", keys.prompts.receive()) }

			// A Lock takes an open prompt away.
			core.request(RuntimeRequest.Lock(accountId))
			keys.finger = TestKeys.Finger.Waits
			val waiting = launch { assertFalse(core.touch(accountId)) }
			keys.prompts.receive()
			core.request(RuntimeRequest.Lock(accountId))
			keys.closedPrompts.receive()
			waiting.join()

			val wrong = core.request(RuntimeRequest.QuickUnlock(accountId, "wrong password"))
			assertEquals(RuntimeErrorCode.CredentialsRejected, (wrong as RuntimeOutcome.Failed).value.code)
			assertTrue(core.request(RuntimeRequest.QuickUnlock(accountId, PASSWORD)) is RuntimeOutcome.Succeeded)

			val left = core.request(RuntimeRequest.RemoveAccount(accountId)) as RuntimeOutcome.Succeeded
			assertTrue(left.value is RuntimeResponse.Teardown)
			shown.until { it.isEmpty() }
			shown.cancel()
		}
		core.shutdown()
		val traces = folder.root.walk().filter { it.isFile && accountId in it.readText(Charsets.ISO_8859_1) }
		assertEquals(emptyList<File>(), traces.toList())
	}

	/**
	 * It is listed, found, opened, copied, thrown away and brought back. Every request of the pages is among
	 * them, so that no answer comes that the app cannot read.
	 */
	private suspend fun useAnItem(core: CoreClient, raw: BitteryCore, accountId: String, server: String) {
		val places = core.observe(ObservationRequest.ItemPlaces(accountId)).first { it.places.vaults.isNotEmpty() }.places
		val vaultId = places.vaults.single().vaultId
		val draft =
			EditableLoginItemData(
				password = "hidden password",
				title = "GitHub",
				totpSecret = "jbsw y3dp ehpk 3pxp",
				url = "github.com",
				username = "lena-brandt",
			)
		core.answer(RuntimeRequest.CreateItem(accountId, EditableItemDraft.Login(draft), vaultId))
		suspend fun listed(place: ItemPlace) =
			core.observe(ObservationRequest.ItemList(accountId, place, null, 60)).first { it.items.isNotEmpty() }.items.single()
		val github = listed(ItemPlace.Everything)
		assertEquals("github.com", github.website)
		assertEquals(listOf(ItemStep.Username, ItemStep.Password, ItemStep.Code), github.steps)
		val open = core.observe(ObservationRequest.OpenItem(accountId, github.itemId)).first() as RuntimeProjection.OpenItem
		assertEquals(github, open.value.item?.listed)

		val key = core.answer(RuntimeRequest.ItemTotpKey(accountId, github.itemId)) as RuntimeResponse.ItemTotpKey
		assertEquals("JBSWY3DPEHPK3PXP", key.key)
		val link = core.answer(RuntimeRequest.ReadTotpLink("otpauth://totp/Stripe:lena?secret=JBSWY3DPEHPK3PXP")) as RuntimeResponse.TotpLinkRead
		assertEquals("Stripe", link.setup?.issuer)
		val written = RuntimeRequest.SuggestItemValues(accountId, vaultId, WrittenLine.LoginTitle("Netflix"))
		assertEquals("netflix.com", (core.answer(written) as RuntimeResponse.ItemValuesSuggested).suggestions.website)
		val made = core.answer(RuntimeRequest.MakePassword(PasswordRecipe.Words(4, WordLanguage.De))) as RuntimeResponse.PasswordMade
		assertEquals(NewPasswordStrength.Fair, made.made.strength)
		assertEquals(NewPasswordStrength.Weak, (core.answer(RuntimeRequest.RatePassword("sommer")) as RuntimeResponse.PasswordRated).strength)
		val guard = checkNotNull(open.value.item?.content?.editGuard)
		fun change(draft: EditableLoginItemData) = RuntimeRequest.UpdateItem(accountId, EditableItemDraft.Login(draft), guard, github.itemId)
		val refused = core.answer(change(draft.copy(title = " "))) as RuntimeResponse.ItemDraftRefused
		assertEquals(ItemDraftField.Title, refused.field)
		assertTrue(core.answer(change(draft.copy(note = "changed", totpSecret = null))) is RuntimeResponse.Accepted)

		val found = core.answer(RuntimeRequest.SearchItems(accountId, "git", null)) as RuntimeResponse.ItemsFound
		assertEquals("GitHub", found.found.elsewhere.single().item.title)
		val password = RuntimeRequest.ReadItemValue(accountId, github.itemId, ItemStep.Password)
		assertEquals("hidden password", (core.answer(password) as RuntimeResponse.ItemValueRead).value)
		val code = core.answer(RuntimeRequest.ItemTotp(accountId, github.itemId)) as RuntimeResponse.ItemTotp
		assertEquals(6, code.code.length)
		for (request in
			listOf(
				RuntimeRequest.NoteItemUsed(accountId, github.itemId),
				RuntimeRequest.NoteVaultOpened(accountId, vaultId),
				RuntimeRequest.RecheckDevice,
				RuntimeRequest.AppLeft(awaitsAnswer = true),
				RuntimeRequest.RecordActivity(accountId),
				RuntimeRequest.NetworkReturned,
				RuntimeRequest.LocalSecuritySettings(accountId),
				RuntimeRequest.SetInactivityTimeout(accountId, "300000"),
				RuntimeRequest.SetMasterPasswordReentryPeriod("1209600000"),
				RuntimeRequest.BiometricAvailability(listOf(accountId)),
				RuntimeRequest.SetBiometricEnabled(accountId, true),
				RuntimeRequest.FindServer(server, true),
				RuntimeRequest.ReadSecretKeyHint("lena@brandt.example", true, server),
				RuntimeRequest.SetItemFavorite(accountId, true, github.itemId),
			))
			core.answer(request)
		assertEquals(github.itemId, listed(ItemPlace.Favorites).itemId)

		raw.ask("trashItem") {
			put("accountId", accountId)
			put("itemId", github.itemId)
		}
		assertTrue(listed(ItemPlace.Trash).deletedAt != null)
		core.answer(RuntimeRequest.RestoreItem(accountId, github.itemId))
		assertEquals(null, listed(ItemPlace.Everything).deletedAt)
		raw.ask("trashItem") {
			put("accountId", accountId)
			put("itemId", github.itemId)
		}
		core.answer(RuntimeRequest.PermanentlyDeleteItem(accountId, github.itemId))
		core.observe(ObservationRequest.ItemList(accountId, ItemPlace.Trash, null, 60)).first { it != null && it.items.isEmpty() }
	}

	/** It is made, looked at, changed, opened for others, closed again and deleted. */
	private suspend fun useAVault(core: CoreClient, accountId: String) {
		suspend fun vault(isThere: (VaultProjection) -> Boolean) =
			core.observe(ObservationRequest.ItemPlaces(accountId)).first { it != null && it.places.vaults.any(isThere) }.places.vaults.first(isThere)
		assertEquals("plane", (core.answer(RuntimeRequest.SuggestVaultIcon("Urlaub")) as RuntimeResponse.VaultIconSuggested).icon)
		val made =
			core.answer(RuntimeRequest.CreateVault(accountId = accountId, name = "Reisen", icon = "plane", color = VaultColor.Pink, shortForm = "RE", vaultType = CreateVaultType.Personal))
		val vaultId = (made as RuntimeResponse.VaultCreationAccepted).vaultId
		assertEquals("RE" to VaultColor.Pink, vault { it.vaultId == vaultId }.let { it.shortForm to it.color })
		core.answer(RuntimeRequest.UpdateVault(accountId = accountId, icon = VaultTextPatch.Set("car"), name = "Auto", shortForm = VaultTextPatch.Clear, vaultId = vaultId))
		assertEquals("car" to null, vault { it.name == "Auto" }.let { it.icon to it.shortForm })

		core.answer(RuntimeRequest.ConvertVaultType(accountId, vaultId, CreateVaultType.Shared))
		val shared = vault { it.vaultId == vaultId && it.vaultType == VaultProjectionType.Team }
		assertTrue(shared.members.single().isYou)
		val team = core.answer(RuntimeRequest.ReadTeamPage(accountId)) as RuntimeResponse.TeamPage
		assertEquals(team.page.user.id, shared.members.single().userId)
		assertEquals(0, (core.answer(RuntimeRequest.CountPasswordsSeen(accountId, listOf(vaultId))) as RuntimeResponse.PasswordsSeenCounted).count)
		val given = core.answer(RuntimeRequest.GiveAccess(accountId, listOf("nobody"), listOf(VaultAccess(VaultRole.Member, vaultId)))) as RuntimeResponse.AccessGiven
		assertEquals(RuntimeErrorCode.AuthorityMissing, given.results.single().refused)
		core.answer(RuntimeRequest.ConvertVaultType(accountId, vaultId, CreateVaultType.Personal))
		core.answer(RuntimeRequest.DeleteVault(accountId, items = 0, trashed = 0, vaultId = vaultId))
		core.observe(ObservationRequest.ItemPlaces(accountId)).first { places -> places != null && places.places.vaults.none { it.vaultId == vaultId } }
	}

	/** One Item of each kind that has everything, partly in a way that nobody could write today. Only its name may change. */
	private suspend fun renameWhatWasImported(core: CoreClient, raw: BitteryCore, accountId: String) {
		val places = core.observe(ObservationRequest.ItemPlaces(accountId)).first { it.places.vaults.isNotEmpty() }.places
		val own = """"notes":"one\ntwo","tags":["Travel"],"customFields":[{"id":"a","label":"","value":"no name","type":"text"},{"id":"b","label":"Shop","value":"https://shop.example","type":"url"},{"id":"c","label":"PIN","value":"12\n34","type":"password"}]"""
		val codes = """"totpSecret":"JBSWY3DPEHPK3PXP","totpAccountName":"lena","totpIssuer":"Other""""
		val drafts =
			listOf(
				""""login","data":{"title":"Old","url":"HTTP://Old.example/ ","urls":["https://one.example/","two.example"],"username":" lena ","password":"two\nlines","note":"older","passwordHistory":[{"password":"before","changedAt":"2024-01-01T00:00:00.000Z"}],$codes,$own}""",
				""""credit-card","data":{"title":"Old","cardNumber":"ends in 4242","expiryDate":"someday","cvv":"12345","pin":"12345678","cardholderName":"Lena","billingAddress":"one\ntwo",$own}""",
				""""identity","data":{"title":"Old","firstName":"Lena","middleName":"Maria","lastName":"Brandt","email":"lena","dateOfBirth":"14.05.1984","ssn":"1","passportNumber":"2","driversLicense":"3","identityCardNumber":"4","phoneNumbers":[{"id":"p","label":"Fax","number":"0221"},{"id":"q","label":"Mobile","number":""}],"addresses":[{"id":"r","street":"Markt 1","zip":"50667","city":"Köln","state":"NRW","country":""}],$own}""",
				""""authenticator","data":{"title":"Old","totpAlgorithm":"SHA512","totpDigits":8,"totpPeriod":90,$codes,$own}""",
				""""secure-note","data":{"title":"Old","note":" one\n\ntwo ","tags":["Travel"]}""",
			)
		raw.ask("importItems") {
			put("accountId", accountId)
			put("vaultId", places.vaults.first().vaultId)
			put("items", Json.parseToJsonElement(drafts.joinToString(",", "[", "]") { """{"favorite":false,"draft":{"category":$it}}""" }))
		}
		val list = ObservationRequest.ItemList(accountId, ItemPlace.Everything, null, 60)
		val imported = core.observe(list).first { it.items.size == drafts.size }.items
		suspend fun read(itemId: String): Pair<JsonElement, String?> {
			val open = core.observe(ObservationRequest.OpenItem(accountId, itemId)).first() as RuntimeProjection.OpenItem
			val content = checkNotNull(open.value.item).content
			val key = if (content.hasTotp) (core.answer(RuntimeRequest.ItemTotpKey(accountId, itemId)) as RuntimeResponse.ItemTotpKey).key else null
			return Json.encodeToJsonElement(content.data) to key
		}
		for (item in imported) {
			val (before, key) = read(item.itemId)
			val saved =
				withContext(Dispatchers.Main) {
					val form = EntryViewModel(core, accountId, item.itemId, "", null, "", Locale.GERMAN)
					while (!form.isOpen) delay(20)
					form.form.text(Line.Title).setTextAndPlaceCursorAtEnd("New")
					form.save(emptyList())
				}
			assertTrue("${item.category}: $saved", saved is Saved.Done)
			val (after, keyAfter) = read(item.itemId)
			assertEquals(before.toString().replace("\"title\":\"Old\"", "\"title\":\"New\""), after.toString())
			assertEquals(key, keyAfter)
		}
		writeWhileSomebodyDeletes(core, accountId, imported.first { it.category == ItemCategory.SecureNote }.itemId)
	}

	/** Whatever somebody has written in the form is still there, and it is kept as a change that was not saved. */
	private suspend fun writeWhileSomebodyDeletes(core: CoreClient, accountId: String, itemId: String) {
		val saved =
			withContext(Dispatchers.Main) {
				val form = EntryViewModel(core, accountId, itemId, "", null, "", Locale.GERMAN)
				while (!form.isOpen) delay(20)
				form.form.text(Line.Text).setTextAndPlaceCursorAtEnd("written meanwhile")
				core.answer(RuntimeRequest.TrashItem(accountId, itemId))
				core.answer(RuntimeRequest.PermanentlyDeleteItem(accountId, itemId))
				core.observe(ObservationRequest.OpenItem(accountId, itemId)).first { (it as RuntimeProjection.OpenItem?)?.value?.item == null }
				assertTrue(form.isChanged)
				form.save(emptyList())
			}
		assertTrue("$saved", saved is Saved.NotSaved)
		val places = core.observe(ObservationRequest.ItemPlaces(accountId)).first { it != null && it.places.unsaved.isNotEmpty() }.places
		assertTrue(places.unsaved.single().hasContent)
	}

	/**
	 * A mistake here locks somebody out, so it is played through with two phones: what the old kit still opens,
	 * what the other phone may do, and what is left on both.
	 */
	private suspend fun liveThroughAnAccount(host: CoreClient, hostId: String, server: String) {
		val email = "jonas-${UUID.randomUUID()}@brandt.example"
		val team = (host.answer(RuntimeRequest.ReadTeamPage(hostId)) as RuntimeResponse.TeamPage).page.team
		val invited = host.answer(RuntimeRequest.CreateTeamInvitation(hostId, email, TeamRole.Member, checkNotNull(team).id, emptyList()))
		val invitation = (invited as RuntimeResponse.TeamInvitationCreated).link.substringAfterLast('/')
		suspend fun phone(): Phone {
			lateinit var raw: BitteryCore
			val directory = folder.newFolder()
			// What one phone has sealed, no other one can open.
			val keys = TestKeys()
			val client = NativeCoreClient { open(directory, keys).also { raw = it } }
			client.observe(status).first()
			return Phone(client, raw, directory, keys)
		}
		fun signIn(password: String, secretKey: String) = RuntimeRequest.SignIn(email, false, password, secretKey, server)
		suspend fun Phone.signIn(password: String, secretKey: String) = (core.answer(signIn(password, secretKey)) as RuntimeResponse.SignedIn).accountId
		suspend fun Phone.isRefused(password: String, secretKey: String) =
			assertEquals(RuntimeErrorCode.CredentialsRejected, (core.request(signIn(password, secretKey)) as RuntimeOutcome.Failed).value.code)
		/** Its Session is over, and until somebody signs in again it goes on with what it has. */
		suspend fun Phone.hasToSignInAgain(why: AccountWaitingReason = AccountWaitingReason.ReauthenticationRequired) {
			core.request(RuntimeRequest.NetworkReturned)
			core.observe(status).first { (it as RuntimeProjection.RuntimeStatus).value.accounts.single().waitingReason == why }
		}
		suspend fun Phone.opensWith(id: String, password: String): Boolean {
			core.request(RuntimeRequest.Lock(id))
			return core.request(RuntimeRequest.QuickUnlock(id, password)) is RuntimeOutcome.Succeeded
		}
		suspend fun Phone.titles(accountId: String) =
			core.observe(ObservationRequest.ItemList(accountId, ItemPlace.Everything, null, 0)).first { it != null }.items.map { it.title }.toSet()

		val own = phone()
		val firstKey = own.raw.ask("prepareSignup").getValue("secretKey").jsonPrimitive.content
		val accountId = own.raw.completeSignup(server, email, invitation)
		val home = own.core.observe(ObservationRequest.ItemPlaces(accountId)).first { it != null && it.places.vaults.isNotEmpty() }.places.vaults.single().vaultId
		val office = (own.core.answer(RuntimeRequest.CreateVault(accountId = accountId, name = "Büro", icon = "briefcase", vaultType = CreateVaultType.Personal)) as RuntimeResponse.VaultCreationAccepted).vaultId
		own.core.observe(ObservationRequest.ItemPlaces(accountId)).first { places -> places != null && places.places.vaults.any { it.vaultId == office } }
		suspend fun make(vaultId: String, title: String) =
			(own.core.answer(RuntimeRequest.CreateItem(accountId, EditableItemDraft.Login(EditableLoginItemData(title = title, password = "x")), vaultId)) as RuntimeResponse.Accepted).itemId
		make(home, "Zu Hause")
		val inOffice = make(office, "Im Büro")
		val both = setOf("Zu Hause", "Im Büro")
		own.core.observe(status).first { (it as RuntimeProjection.RuntimeStatus).value.accounts.single().unsentChanges == 0L }

		// The master password. The other phone has to sign in again, and the old one opens nothing.
		val other = phone()
		val otherId = other.signIn(PASSWORD, firstKey)
		other.core.observe(ObservationRequest.ItemList(otherId, ItemPlace.Everything, null, 0)).first { it.items.map { item -> item.title }.toSet() == both }
		own.core.answer(RuntimeRequest.ChangeCredentials(accountId, CredentialChange.MasterPassword(NEXT_PASSWORD), PASSWORD))
		assertEquals(both, own.titles(accountId))
		other.hasToSignInAgain()
		assertFalse(other.opensWith(otherId, PASSWORD))
		assertTrue(other.opensWith(otherId, NEXT_PASSWORD))
		other.isRefused(PASSWORD, firstKey)

		// A new Secret Key. It counts only once somebody has saved it.
		val prepared = own.core.answer(RuntimeRequest.PrepareAccountKey(accountId = accountId, currentMasterPassword = NEXT_PASSWORD, kind = AccountKeyKind.SecretKey)) as RuntimeResponse.AccountKeyPrepared
		val nextKey = checkNotNull(prepared.kit.secretKey)
		phone().run {
			signIn(NEXT_PASSWORD, firstKey)
			core.shutdown()
		}
		own.core.answer(RuntimeRequest.ChangeCredentials(accountId, CredentialChange.SecretKey, NEXT_PASSWORD))
		assertEquals(both, own.titles(accountId))
		other.hasToSignInAgain()
		assertFalse("it needs the new Secret Key too", other.opensWith(otherId, NEXT_PASSWORD))
		other.isRefused(NEXT_PASSWORD, firstKey)
		val again = other.signIn(NEXT_PASSWORD, nextKey)
		other.core.observe(ObservationRequest.ItemList(again, ItemPlace.Everything, null, 0)).first { it.items.map { item -> item.title }.toSet() == both }

		// A journey. What stays at home is on neither phone, and comes back after it.
		assertEquals(TravelModeCommandResult.Confirmed, (own.core.answer(RuntimeRequest.EnableTravelMode(accountId, listOf(home))) as RuntimeResponse.TravelMode).result)
		other.core.request(RuntimeRequest.NetworkReturned)
		for ((phone, id) in listOf(own to accountId, other to again)) {
			phone.core.observe(ObservationRequest.ItemList(id, ItemPlace.Everything, null, 0)).first { it.items.map { item -> item.title } == listOf("Zu Hause") }
			assertEquals("nothing of its Items is on the disk", emptyList<File>(), phone.filesWith(inOffice))
		}
		val wrong = own.core.answer(RuntimeRequest.DisableTravelMode(accountId, PASSWORD)) as RuntimeResponse.TravelMode
		assertEquals(TravelModeCommandResult.RetryRequired, wrong.result)
		assertEquals("the old password ends no journey", setOf("Zu Hause"), own.titles(accountId))
		assertEquals(TravelModeCommandResult.Confirmed, (own.core.answer(RuntimeRequest.DisableTravelMode(accountId, NEXT_PASSWORD)) as RuntimeResponse.TravelMode).result)
		other.core.request(RuntimeRequest.NetworkReturned)
		for ((phone, id) in listOf(own to accountId, other to again))
			phone.core.observe(ObservationRequest.ItemList(id, ItemPlace.Everything, null, 0)).first { it.items.map { item -> item.title }.toSet() == both }

		// A restart shows whether the phone has kept what belongs to the new credentials.
		own.core.shutdown()
		val restarted = NativeCoreClient { open(own.directory, own.keys) }
		assertTrue(restarted.request(RuntimeRequest.QuickUnlock(accountId, PASSWORD)) is RuntimeOutcome.Failed)
		restarted.answer(RuntimeRequest.QuickUnlock(accountId, NEXT_PASSWORD))

		// The end.
		val mismatch = restarted.answer(RuntimeRequest.DeleteAccount(accountId, "somebody@else.example", NEXT_PASSWORD)) as RuntimeResponse.AccountDeletion
		assertEquals(AccountDeletionOutcome.ConfirmationEmailMismatch, mismatch.outcome)
		val deleted = restarted.answer(RuntimeRequest.DeleteAccount(accountId, email, NEXT_PASSWORD)) as RuntimeResponse.AccountDeletion
		assertTrue(deleted.outcome is AccountDeletionOutcome.Deleted)
		restarted.shutdown()
		assertEquals(emptyList<File>(), own.filesWith(accountId))
		other.hasToSignInAgain(AccountWaitingReason.AccountDeleted)
		assertFalse(other.opensWith(again, NEXT_PASSWORD))
		other.isRefused(NEXT_PASSWORD, nextKey)
		other.core.shutdown()
	}

	/** Somebody's phone, with everything that it keeps. */
	private class Phone(val core: NativeCoreClient, val raw: BitteryCore, val directory: File, val keys: TestKeys) {
		fun filesWith(id: String) = directory.walk().filter { it.isFile && id in it.readText(Charsets.ISO_8859_1) }.toList()
	}

	private val RuntimeProjection?.places get() = (this as RuntimeProjection.ItemPlaces).value

	private val RuntimeProjection?.items
		get() = (this as RuntimeProjection.ItemList?)?.value?.sections.orEmpty().flatMap { it.items }

	private suspend fun CoreClient.answer(request: RuntimeRequest): RuntimeResponse {
		val outcome = request(request)
		assertTrue("$request: ${(outcome as? RuntimeOutcome.Failed)?.value?.code}", outcome is RuntimeOutcome.Succeeded)
		return (outcome as RuntimeOutcome.Succeeded).value
	}

	/** Answers with the ID of a new Account. */
	private suspend fun BitteryCore.signUp(server: String): String {
		ask("prepareSignup")
		return completeSignup(server, "lena-${UUID.randomUUID()}@brandt.example")
	}

	private suspend fun BitteryCore.completeSignup(server: String, email: String, invitation: String? = null): String {
		val signedUp =
			ask("completeSignup") {
				put("serverUrl", server)
				put("email", email)
				put("name", "Lena Brandt")
				put("vaultName", "Privat")
				put("masterPassword", PASSWORD)
				put("invitationToken", invitation)
				put("insecureTransportConfirmed", false)
			}
		return signedUp.getValue("accountId").jsonPrimitive.content
	}

	private suspend fun ReceiveChannel<RuntimeProjection?>.until(isReached: (List<AccountStatus>) -> Boolean) {
		while (true) if (isReached((receive() as RuntimeProjection.RuntimeStatus).value.accounts)) return
	}

	private suspend fun CoreClient.touch(accountId: String): Boolean {
		val outcome = request(RuntimeRequest.BiometricUnlock(accountId, "Bittery entsperren")) as RuntimeOutcome.Succeeded
		return (outcome.value as RuntimeResponse.BiometricUnlock).accounts.single().failure == null
	}

	/** For what no screen of the app asks, so that its protocol stays as small as the app. */
	private suspend fun BitteryCore.ask(
		type: String,
		fields: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {},
	): JsonObject {
		val request = buildJsonObject {
			put("type", type)
			fields()
		}
		val outcome = Json.parseToJsonElement(request(request.toString())).jsonObject
		assertEquals("$type: $outcome", "succeeded", outcome.getValue("type").jsonPrimitive.content)
		return outcome.getValue("value").jsonObject
	}

	private companion object {
		const val PASSWORD = "correct horse battery staple"
		const val NEXT_PASSWORD = "another horse battery staple"
		const val SECRET_KEY = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"
	}
}
