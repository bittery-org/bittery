package com.bittery.mobile.ui

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.snapshots.Snapshot
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.Address
import com.bittery.mobile.core.protocol.AttachmentProjection
import com.bittery.mobile.core.protocol.AuthenticatorItemData
import com.bittery.mobile.core.protocol.CreditCardItemData
import com.bittery.mobile.core.protocol.CustomField
import com.bittery.mobile.core.protocol.CustomFieldKind
import com.bittery.mobile.core.protocol.DraftPlace
import com.bittery.mobile.core.protocol.EditableItemDraft
import com.bittery.mobile.core.protocol.FormDraft
import com.bittery.mobile.core.protocol.IdentityItemData
import com.bittery.mobile.core.protocol.ItemAuthor
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemDraftField
import com.bittery.mobile.core.protocol.ItemEditGuard
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.ItemProjection
import com.bittery.mobile.core.protocol.ItemProjectionStatus
import com.bittery.mobile.core.protocol.ItemSuggestions
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.NewPassword
import com.bittery.mobile.core.protocol.NewPasswordStrength
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.OpenItemProjection
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.PhoneNumber
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.PublicLoginItemData
import com.bittery.mobile.core.protocol.PublicPasskey
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TotpAlgorithm
import com.bittery.mobile.core.protocol.TotpSetup
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.core.protocol.WrittenLine
import com.bittery.mobile.ui.items.entry.AnotherWebsite
import com.bittery.mobile.ui.items.entry.AttachedFile
import com.bittery.mobile.ui.items.entry.EntryViewModel
import com.bittery.mobile.ui.items.entry.Line
import com.bittery.mobile.ui.items.entry.NewFile
import com.bittery.mobile.ui.items.entry.OwnField
import com.bittery.mobile.ui.items.entry.Saved
import com.bittery.mobile.ui.items.entry.editable
import com.bittery.mobile.ui.items.entry.keptForm
import com.bittery.mobile.ui.items.entry.written
import java.util.Locale
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val KEY = "JBSWY3DPEHPK3PXP"

@OptIn(ExperimentalCoroutinesApi::class)
class EntryViewModelTest {
	/** Knows Netflix, refuses the card number `4111`, and has [stored] as the only Item. */
	private class Notebook(private val stored: PublicItemDraft? = null, private val hasTotp: Boolean = false) : CoreClient {
		val saved = mutableListOf<RuntimeRequest>()

		val vault = MutableStateFlow("private")
		var refusesMoves = false

		/** What a file hears whose Item the Server did not let go to its new Vault. */
		var refusal: RuntimeErrorCode? = null

		/** What Core keeps over a Lock. */
		var draft: FormDraft? = null

		var isGone = false

		/** The files that the Item has at the Server. */
		val attached = MutableStateFlow(emptyList<AttachmentProjection>())
		var files by attached::value

		/** A file on its way, until the test says how that ends. */
		var upload: CompletableDeferred<RuntimeOutcome>? = null

		/** These do not wait for that. */
		var arrives = emptySet<String>()

		/** Core has taken the change, and its answer is still on the way. */
		var answer: CompletableDeferred<Unit>? = null

		/** How often Core heard that somebody is there. */
		var uses = 0

		override fun observe(observation: ObservationRequest): Flow<RuntimeProjection?> =
			if (observation is ObservationRequest.ItemPlaces)
				flowOf(RuntimeProjection.ItemPlaces(ItemPlacesProjection("lena", 1, VaultColor.Teal, emptyList(), emptyList(), vaults = listOf("private", "team").map(::home))))
			else if (isGone) flowOf(RuntimeProjection.OpenItem(OpenItemProjection("lena", null)))
			else combine(vault, attached) { vaultId, _ -> item(vaultId) }

		private fun home(vaultId: String) =
			VaultProjection(vaultId = vaultId, name = vaultId, color = VaultColor.Teal, vaultType = VaultProjectionType.Personal, role = VaultRole.Owner, keyRotationDue = false, members = emptyList())

		private fun item(vaultId: String): RuntimeProjection {
			val data = checkNotNull(stored)
			val content =
				ItemProjection(
					accountId = "lena",
					attachments = files,
					changedBy = ItemAuthor.You,
					createdAt = "2026-12-01T10:00:00Z",
					data = data,
					editGuard = ItemEditGuard("content", "item", vaultId),
					favorite = false,
					hasTotp = hasTotp,
					itemId = "item",
					status = ItemProjectionStatus.Authoritative,
					updatedAt = "2026-12-01T10:00:00Z",
					vaultId = vaultId,
				)
			val listed = ListedItem(category = ItemCategory.Login, favorite = false, itemId = "item", status = content.status, steps = emptyList(), title = "", vaultId = vaultId)
			return RuntimeProjection.OpenItem(OpenItemProjection("lena", OpenedItem(content = content, listed = listed)))
		}

		var isOnline = true
		/** The Server hears about a file only when the Item is where it should be. */
		val placesOfFiles = mutableListOf<String?>()

		override suspend fun request(request: RuntimeRequest, file: Int): RuntimeOutcome {
			refusal?.let { return RuntimeOutcome.Failed(RuntimeError(it, "")) }
			if (!isOnline) return RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.ConnectionRequired, ""))
			if ((request as RuntimeRequest.UploadAttachment).name !in arrives) upload?.let { return it.await() }
			saved += request
			placesOfFiles += request.vaultId
			return RuntimeOutcome.Succeeded(RuntimeResponse.AttachmentUploaded(request.name, "3"))
		}

		override suspend fun request(request: RuntimeRequest): RuntimeOutcome {
			val answer =
				when (request) {
					is RuntimeRequest.SuggestItemValues -> RuntimeResponse.ItemValuesSuggested(suggest(request.written))
					is RuntimeRequest.CountTwins -> RuntimeResponse.TwinsCounted(0)
					is RuntimeRequest.ReadTotpLink ->
						RuntimeResponse.TotpLinkRead(TotpSetup("lena", TotpAlgorithm.Sha256, 6, "Stripe", 30, KEY).takeIf { request.link.startsWith("otpauth://") })
					is RuntimeRequest.ItemTotpKey -> RuntimeResponse.ItemTotpKey(KEY)
					is RuntimeRequest.RatePassword -> RuntimeResponse.PasswordRated(NewPasswordStrength.Weak)
					is RuntimeRequest.MakePassword -> RuntimeResponse.PasswordMade(NewPassword("made-by-core", request.recipe, NewPasswordStrength.Strong))
					is RuntimeRequest.CreateItem, is RuntimeRequest.UpdateItem, is RuntimeRequest.MoveItem -> {
						saved += request
						((request as? RuntimeRequest.UpdateItem)?.targetVaultId ?: (request as? RuntimeRequest.MoveItem)?.targetVaultId)?.let { if (!refusesMoves) vault.value = it }
						answer?.await()
						val card = (request as? RuntimeRequest.CreateItem)?.draft as? EditableItemDraft.CreditCard
						if (card?.data?.cardNumber == "4111") RuntimeResponse.ItemDraftRefused(ItemDraftField.CardNumber)
						else RuntimeResponse.Accepted("new", "operation", "2")
					}
					is RuntimeRequest.CheckItemDraft ->
						if ((request.draft as EditableItemDraft.Login).data.title.isBlank()) RuntimeResponse.ItemDraftRefused(ItemDraftField.Title) else RuntimeResponse.ItemDraftFits
					is RuntimeRequest.ReadDraft -> RuntimeResponse.DraftRead(draft)
					is RuntimeRequest.KeepDraft -> {
						draft = FormDraft(content = request.content, place = request.place, vaultId = request.vaultId)
						RuntimeResponse.Noted
					}
					is RuntimeRequest.DropDraft -> {
						draft = null
						RuntimeResponse.Noted
					}
					RuntimeRequest.RecordActivity("lena") -> {
						uses++
						RuntimeResponse.ActivityRecorded
					}
					is RuntimeRequest.NoteMadePassword -> {
						saved += request
						RuntimeResponse.Noted
					}
					is RuntimeRequest.DeleteAttachment -> {
						saved += request
						files = files.filter { it.attachmentId != request.attachmentId }
						RuntimeResponse.AttachmentDeleted("lena", request.attachmentId)
					}
					is RuntimeRequest.RenameAttachment -> {
						saved += request
						RuntimeResponse.AttachmentRenamed("lena", request.attachmentId)
					}
					else -> error("not asked here: $request")
				}
			return RuntimeOutcome.Succeeded(answer)
		}

		private fun suggest(written: WrittenLine?): ItemSuggestions {
			val netflix = { text: String -> "netflix".takeIf { it in text.lowercase() } }
			return when (written) {
				is WrittenLine.LoginTitle ->
					ItemSuggestions(usernames = emptyList(), website = netflix(written.text)?.let { "$it.com" }.orEmpty(), title = "Netflix".takeIf { '.' in written.text })
				is WrittenLine.Website -> ItemSuggestions(usernames = emptyList(), title = netflix(written.text)?.let { "Netflix" }.orEmpty())
				else -> ItemSuggestions(usernames = listOf("lena@brandt.example"))
			}
		}
	}

	private val main = UnconfinedTestDispatcher()

	@Before fun setUp() = Dispatchers.setMain(main)

	@After fun tearDown() = Dispatchers.resetMain()

	private fun open(core: CoreClient, itemId: String? = null) = EntryViewModel(core, "lena", itemId, "", "private", "Lena Brandt", Locale.GERMAN)

	private fun EntryViewModel.write(line: Line, text: String) {
		form.text(line).setTextAndPlaceCursorAtEnd(text)
		Snapshot.sendApplyNotifications()
	}

	private fun EntryViewModel.read(line: Line) = form.text(line).text.toString()

	private val login =
		PublicLoginItemData(
			customFields = listOf(CustomField("field", "PIN", CustomFieldKind.Password, "1234")),
			password = "old",
			title = "GitHub",
			totpIssuer = "GitHub",
			url = "https://github.com/",
			urls = listOf("https://github.example/login"),
			username = "lena-brandt",
		)

	@Test
	fun `name and website of a new login complete each other, but never what somebody wrote`() {
		val model = open(Notebook())
		assertEquals(listOf("lena@brandt.example"), model.usernames)
		model.write(Line.Title, "Netflix")
		assertEquals("netflix.com", model.read(Line.Website))
		model.write(Line.Title, "Films")
		assertEquals("", model.read(Line.Website))
		model.write(Line.Website, "netflix.com/de")
		assertEquals("Films", model.read(Line.Title))

		val other = open(Notebook())
		other.write(Line.Website, "netflix.com")
		assertEquals("Netflix", other.read(Line.Title))
	}

	@Test
	fun `a website written as the name becomes both once somebody goes on`() {
		val model = open(Notebook())
		model.write(Line.Title, "netflix.com")
		assertEquals("netflix.com", model.read(Line.Title))
		model.leaveTitle()
		assertEquals("Netflix", model.read(Line.Title))
		assertEquals("netflix.com", model.read(Line.Website))
	}

	@Test
	fun `a form that opens before the Vaults are here takes the first one that comes`() = runTest {
		val core = Notebook()
		val model = EntryViewModel(core, "lena", null, "", null, "Lena Brandt", Locale.GERMAN)
		model.write(Line.Title, "Bank")
		assertNull(model.save(emptyList()))
		assertTrue(model.form.isVaultMissing)
		model.offerVault("private")
		assertFalse(model.form.isVaultMissing)
		model.offerVault("team")
		assertEquals("private", model.form.vaultId)
		assertTrue(model.save(listOf("private", "team")) is Saved.Done)
		assertEquals("private", (core.saved.single() as RuntimeRequest.CreateItem).vaultId)
	}

	@Test
	fun `a line that cannot be right is named, and nothing is lost`() = runTest {
		val core = Notebook()
		val model = open(core)
		assertTrue(model.isNothingYet)
		model.choose(ItemCategory.CreditCard)
		assertEquals("Lena Brandt", model.read(Line.CardHolder))
		model.write(Line.CardNumber, "4111")
		assertNull(model.save(listOf("private", "team")))
		assertEquals(Line.CardNumber, model.form.problem)
		model.write(Line.CardNumber, "4111111111111111")
		assertNull(model.form.problem)
		assertEquals("new", (model.save(listOf("private", "team")) as Saved.Done).itemId)
	}

	@Test
	fun `whatever nobody touches is no change, and nothing is sent for it`() = runTest {
		val drafts =
			listOf(
				PublicItemDraft.Login(login),
				PublicItemDraft.CreditCard(CreditCardItemData(cardNumber = "3782 822463 10005", expiryDate = "8/2029", title = "Amex")),
				PublicItemDraft.Identity(
					IdentityItemData(
						addresses = listOf(Address("Köln", "", "address", "", "Am Markt 1", "50667")),
						dateOfBirth = "1984-05-14",
						phoneNumbers = listOf(PhoneNumber("phone", "Fax", "0221 1")),
						title = "Lena",
					),
				),
			)
		for (draft in drafts) {
			val core = Notebook(draft)
			val model = open(core, "item")
			assertFalse(model.isChanged)
			model.form.add(AnotherWebsite())
			assertFalse("an empty line is nothing yet", model.isChanged)
			assertTrue(model.save(listOf("private", "team")) is Saved.Done)
			assertEquals(emptyList<RuntimeRequest>(), core.saved)
		}
	}

	@Test
	fun `what an old import has brought is still the same after somebody changes the name`() = runTest {
		val strange =
			listOf(
				PublicItemDraft.CreditCard(CreditCardItemData(cardNumber = "ends in 4242", expiryDate = "someday", title = "Card")),
				PublicItemDraft.CreditCard(CreditCardItemData(cardNumber = "42424242424242424242424242", expiryDate = "0829", pin = "12345678", title = "Card")),
				PublicItemDraft.CreditCard(CreditCardItemData(cardNumber = "3782 822463 10005", expiryDate = "8/2029", title = "Card")),
				PublicItemDraft.Identity(
					IdentityItemData(dateOfBirth = "19840514", phoneNumbers = listOf(PhoneNumber("phone", "Fax", "0221 1")), title = "Lena"),
				),
				PublicItemDraft.Identity(IdentityItemData(dateOfBirth = "14.05.1984", ssn = "one\ntwo", title = "Lena")),
				PublicItemDraft.Login(login.copy(password = "two\nlines", totpIssuer = null)),
				PublicItemDraft.Login(
					login.copy(
						customFields =
							listOf(
								CustomField("a", "", CustomFieldKind.Text, "without a name"),
								CustomField("b", "Shop", CustomFieldKind.Url, "https://shop.example"),
								CustomField("c", "Mail", CustomFieldKind.Email, "lena@brandt.example"),
							),
						note = "an older kind of note",
						totpDigits = 5,
						totpPeriod = 300,
						url = "HTTP://Old.example/ ",
					),
				),
			)
		for (draft in strange) {
			val core = Notebook(draft, hasTotp = draft is PublicItemDraft.Login)
			val model = open(core, "item")
			model.write(Line.Title, "Another name")
			assertTrue(model.save(listOf("private", "team")) is Saved.Done)
			val sent = (core.saved.single() as RuntimeRequest.UpdateItem).draft
			val expected = draft.editable(codeKey = null).let {
				when (it) {
					is EditableItemDraft.CreditCard -> EditableItemDraft.CreditCard(it.data.copy(title = "Another name"))
					is EditableItemDraft.Identity -> EditableItemDraft.Identity(it.data.copy(title = "Another name"))
					is EditableItemDraft.Login -> EditableItemDraft.Login(it.data.copy(title = "Another name"))
					else -> it
				}
			}
			assertEquals(expected.withoutEmpty(), sent.withoutEmpty())
		}
	}

	/** Core reads an empty text where there was none as nothing. */
	private fun EditableItemDraft.withoutEmpty(): Any =
		Json.parseToJsonElement(Json.encodeToString(this)).jsonObject.getValue("data").jsonObject.filterValues { it != JsonPrimitive("") && it != JsonNull && it != JsonArray(emptyList()) }

	@Test
	fun `what was taken away can be brought back until the form is saved`() = runTest {
		val core = Notebook(PublicItemDraft.Login(login), hasTotp = true)
		val model = open(core, "item")
		val pin = model.form.fields.single()
		model.form.remove(pin)
		model.form.remove(Line.CodeKey)
		assertTrue(model.isChanged)
		model.form.bringBack(pin)
		model.form.bringBack(Line.CodeKey)
		assertFalse(model.isChanged)
		model.form.remove(pin)
		model.save(listOf("private", "team"))
		val data = (core.saved.single() as RuntimeRequest.UpdateItem).draft.let { it as EditableItemDraft.Login }.data
		assertEquals(emptyList<CustomField>(), data.customFields)
		assertNull("nobody touched the key, so Core keeps its own", data.totpSecret)

		model.form.remove(Line.CodeKey)
		model.save(listOf("private", "team"))
		assertEquals("", ((core.saved.last() as RuntimeRequest.UpdateItem).draft as EditableItemDraft.Login).data.totpSecret)
	}

	@Test
	fun `nothing that somebody wrote is lost when they choose another kind`() = runTest {
		val core = Notebook()
		val model = open(core)
		model.choose(ItemCategory.Identity)
		model.choose(ItemCategory.CreditCard)
		model.choose(ItemCategory.Login)
		assertFalse("the kind alone is nothing yet", model.isChanged)
		model.write(Line.Title, "Tür")
		model.write(Line.Username, "lena")
		model.form.add(Line.Note)
		model.write(Line.Note, "Zweimal klingeln")
		assertFalse(model.hasLeftover)
		model.choose(ItemCategory.SecureNote)
		assertTrue(model.hasLeftover)
		assertEquals("Zweimal klingeln", model.form.text(Line.Text).text.toString())
		model.choose(ItemCategory.Login)
		assertFalse(model.hasLeftover)
		model.save(listOf("private", "team"))
		val login = (core.saved.single() as RuntimeRequest.CreateItem).draft as EditableItemDraft.Login
		assertEquals("lena" to "Zweimal klingeln", login.data.username to login.data.notes)
	}

	@Test
	fun `a passkey goes when the form is saved, and the others stay`() = runTest {
		val core = Notebook(PublicItemDraft.Login(PublicLoginItemData(title = "Shop", passkeys = listOf(passkey("old"), passkey("new")))))
		val model = open(core, "item")
		assertFalse(model.isChanged)
		model.form.remove(model.form.passkeys.first())
		assertTrue(model.isChanged)
		model.save(listOf("private", "team"))
		assertEquals(listOf("old"), (core.saved.single() as RuntimeRequest.UpdateItem).removedPasskeys)
	}

	@Test
	fun `a password that Bittery made is remembered once it is saved, and not before`() = runTest {
		val core = Notebook()
		val model = open(core)
		model.write(Line.Title, "Shop")
		model.maker.make()
		model.maker.make()
		assertEquals(emptyList<RuntimeRequest>(), core.saved)
		model.save(listOf("private", "team"))
		assertEquals("made-by-core", core.saved.filterIsInstance<RuntimeRequest.NoteMadePassword>().single().password)
	}

	@Test
	fun `a Vault that is gone meanwhile is asked for again, and what was written stays`() = runTest {
		val core = Notebook()
		val model = open(core)
		model.write(Line.Title, "Shop")
		model.form.vaultId = "team"
		assertNull(model.save(listOf("private")))
		assertTrue(model.form.isVaultMissing)
		assertEquals(emptyList<RuntimeRequest>(), core.saved)
		model.form.vaultId = "private"
		assertTrue(model.save(listOf("private")) is Saved.Done)
	}

	@Test
	fun `what somebody writes and where they put it is one change, and the files follow`() = runTest {
		val core = Notebook(PublicItemDraft.Login(PublicLoginItemData(title = "Shop")))
		val model = open(core, "item")
		model.write(Line.Title, "Laden")
		model.form.vaultId = "team"
		model.form.add(picked("one.pdf"))
		core.isOnline = false
		assertEquals("the rest is saved, and the form says so", 1, (model.save(listOf("private", "team")) as Saved.FilesMissing).count)
		val sent = core.saved.single() as RuntimeRequest.UpdateItem
		assertEquals("the old Vault sees nothing of it", "team", sent.targetVaultId)
		core.isOnline = true
		assertTrue(model.save(listOf("private", "team")) is Saved.Done)
		assertEquals("the rest is not sent again", listOf(true, false), core.saved.map { it is RuntimeRequest.UpdateItem })
		assertEquals(listOf<String?>("team"), core.placesOfFiles)
		assertFalse(model.isChanged)
	}

	/** Lets the pause after the last letter pass. */
	private fun pause() {
		Snapshot.sendApplyNotifications()
		main.scheduler.advanceTimeBy(1_100)
	}

	@Test
	fun `what somebody was writing stands there again after a lock`() {
		val core = Notebook(PublicItemDraft.Login(login))
		val model = open(core, "item")
		model.write(Line.Password, "half a passw")
		model.form.add(OwnField(CustomFieldKind.Text).apply { label.setTextAndPlaceCursorAtEnd("Filiale") })
		model.form.remove(model.form.fields.first())
		model.form.vaultId = "team"
		pause()
		assertEquals(DraftPlace.Item("item"), core.draft?.place)
		assertEquals("team", core.draft?.vaultId)

		val again = open(core, "item")
		assertEquals(model.form.written(), again.form.written())
		assertTrue("what the Item had already is still known", again.form.fields.first() in again.form.stored)
		assertTrue(again.isChanged)
		again.write(Line.Password, "old")
		again.form.fields.removeAt(1)
		again.form.bringBack(again.form.fields.first())
		again.form.vaultId = "private"
		assertFalse("the Item is the one from before", again.isChanged)
		pause()
		assertNull("nothing is left to keep", core.draft)
	}

	@Test
	fun `what somebody wrote about an Item that is gone becomes a new one, without its files and passkeys`() = runTest {
		val core = Notebook(PublicItemDraft.Login(login.copy(passkeys = listOf(passkey("one")))))
		val model = open(core, "item")
		model.write(Line.Password, "half a passw")
		model.form.add(picked("one.pdf"))
		pause()
		core.isGone = true
		assertNull(core.keptForm("lena")?.itemId)
		val again = open(core)
		assertEquals("half a passw", again.read(Line.Password))
		assertTrue(again.form.passkeys.isEmpty() && again.form.files.isEmpty())
		assertEquals("somebody has to choose them again", listOf("one.pdf"), again.missing)
		assertTrue(again.save(listOf("private")) is Saved.Done)
		assertEquals("half a passw", ((core.saved.last() as RuntimeRequest.CreateItem).draft as EditableItemDraft.Login).data.password)
	}

	@Test
	fun `whoever leaves the app right after a letter finds it again`() = runTest {
		val core = Notebook(PublicItemDraft.Login(login))
		val model = open(core)
		model.write(Line.Title, "Half a na")
		assertNull("nobody waits for each letter", core.draft)
		model.keep()
		assertEquals("Half a na", open(core).read(Line.Title))
	}

	/** The Lock ends the file, and the change of the text would have come after it. */
	@Test
	fun `what somebody wrote is kept while its files are on their way`() = runTest(main) {
		val core = Notebook(PublicItemDraft.Login(login))
		core.files = listOf(AttachmentProjection("lena", "old", "application/pdf", "2026-12-01T10:00:00Z", 3, "item", "old.pdf", "lena", "private"))
		val model = open(core, "item")
		model.write(Line.Password, "a new password")
		model.form.remove(model.form.files.single())
		model.form.add(picked("large.pdf"))
		core.upload = CompletableDeferred()
		val saving = async { model.save(listOf("private")) }
		val uses = core.uses
		model.keep()
		assertEquals("nobody has typed anything", uses, core.uses)
		core.upload?.complete(RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.Cancelled, "")))
		assertTrue(saving.await() is Saved.Problem)

		core.upload = null
		val again = open(core, "item")
		assertEquals("a new password", again.read(Line.Password))
		assertEquals("somebody has to choose it again", listOf("large.pdf"), again.missing)
		assertTrue("the other one is deleted by now", again.form.files.isEmpty())
		assertTrue(again.save(listOf("private")) is Saved.Done)
		assertEquals("a new password", ((core.saved.last() as RuntimeRequest.UpdateItem).draft as EditableItemDraft.Login).data.password)
		assertNull(core.draft)
	}

	@Test
	fun `whoever leaves while Core takes the change does not find a draft of it afterwards`() = runTest(main) {
		for (itemId in listOf(null, "item")) {
			val core = Notebook(PublicItemDraft.Login(login))
			val model = open(core, itemId)
			model.write(Line.Title, "Laden")
			pause()
			core.answer = CompletableDeferred()
			val saving = async { model.save(listOf("private")) }
			val leaving = launch { model.keep() }
			assertFalse("Core may still say no", leaving.isCompleted)
			core.answer?.complete(Unit)
			leaving.join()
			assertTrue(saving.await() is Saved.Done)
			model.keep()
			pause()
			assertNull(core.draft)
		}
	}

	@Test
	fun `a move and a change of files alone leave no draft either`() = runTest(main) {
		val core = Notebook(PublicItemDraft.Login(login))
		for (change in listOf<(EntryViewModel) -> Unit>({ it.form.vaultId = "team" }, { it.form.add(picked("one.pdf")) })) {
			val model = open(core, "item")
			change(model)
			pause()
			assertFalse(core.draft == null)
			assertTrue(model.save(listOf("private", "team")) is Saved.Done)
			assertNull(core.draft)
		}
	}

	@Test
	fun `a new Item is kept as well, and the form of another one does not get it`() {
		val core = Notebook(PublicItemDraft.Login(login))
		val model = open(core)
		model.choose(ItemCategory.Identity)
		model.write(Line.FirstName, "Lena")
		pause()
		assertEquals(DraftPlace.New(ItemCategory.Identity), core.draft?.place)
		assertEquals("GitHub", open(core, "item").read(Line.Title))
		val again = open(core)
		assertEquals(ItemCategory.Identity, again.form.category)
		assertEquals("Lena", again.read(Line.FirstName))
		core.draft = core.draft?.copy(content = "from an older app")
		assertEquals("", open(core).read(Line.FirstName))
	}

	@Test
	fun `a form does not wait for an Item that never gets there`() = runTest {
		val core = Notebook(PublicItemDraft.Login(PublicLoginItemData(title = "Shop")))
		core.refusesMoves = true
		val model = open(core, "item")
		model.form.vaultId = "team"
		model.form.add(picked("one.pdf"))
		assertTrue(model.save(listOf("private", "team")) is Saved.NotSaved)
		assertFalse(model.isSaving)
		assertTrue("no file goes to a Vault where the Item is not", core.placesOfFiles.isEmpty())
	}

	@Test
	fun `a move that is refused while a file waits was not saved, now and with another try`() = runTest {
		suspend fun saveWith(first: Notebook.() -> Unit, then: Notebook.() -> Unit): List<Saved?> {
			val core = Notebook(PublicItemDraft.Login(PublicLoginItemData(title = "Shop")))
			val model = open(core, "item")
			model.form.vaultId = "team"
			model.form.add(picked("one.pdf"))
			core.first()
			return listOf(model.save(listOf("private", "team")), model.run { core.then(); save(listOf("private", "team")) })
		}
		assertTrue(saveWith({ refusal = RuntimeErrorCode.NotApplied }, {}).first() is Saved.NotSaved)
		val (missing, refused) = saveWith({ isOnline = false }, { refusal = RuntimeErrorCode.NotApplied })
		assertTrue(missing is Saved.FilesMissing)
		assertTrue("trying again can never help", refused is Saved.NotSaved)
		// After a time without a connection Core only says that something is not there.
		fun Notebook.missing() { refusal = RuntimeErrorCode.AuthorityMissing }
		val (_, back) = saveWith({ isOnline = false }) {
			vault.value = "private"
			missing()
		}
		assertTrue("the Item is where it was", back is Saved.NotSaved)
		assertTrue("only a file is gone", saveWith({ missing() }, {}).first() is Saved.FilesMissing)
	}

	@Test
	fun `whoever goes on writing after a move does it where the Item is`() = runTest {
		val core = Notebook(PublicItemDraft.Login(PublicLoginItemData(title = "Shop")))
		val model = open(core, "item")
		model.form.vaultId = "team"
		model.form.add(picked("one.pdf"))
		core.isOnline = false
		model.save(listOf("private", "team"))
		core.isOnline = true
		model.write(Line.Title, "Laden")
		assertTrue(model.save(listOf("private", "team")) is Saved.Done)
		val edit = core.saved.filterIsInstance<RuntimeRequest.UpdateItem>().single()
		assertEquals("team", edit.guard.vaultId)
		assertNull(edit.targetVaultId)
	}

	@Test
	fun `another Vault is a move, and only that`() = runTest {
		val core = Notebook(PublicItemDraft.Login(login))
		val model = open(core, "item")
		model.form.vaultId = "house"
		assertTrue(model.isChanged)
		model.save(listOf("private", "house"))
		assertEquals(listOf(RuntimeRequest.MoveItem("lena", "item", "house")), core.saved)
	}

	@Test
	fun `a link for an authenticator fills in everything it knows`() {
		val model = open(Notebook())
		model.choose(ItemCategory.Authenticator)
		model.write(Line.CodeKey, "otpauth://totp/Stripe:lena?secret=$KEY")
		assertEquals(listOf("Stripe", KEY, "lena"), listOf(Line.Title, Line.CodeKey, Line.CodeAccount).map { model.read(it) })
		assertTrue(model.form.has(Line.CodeSettings))
		assertEquals(TotpAlgorithm.Sha256, model.form.code.algorithm)
	}

	@Test
	fun `a password that Bittery made keeps its rating until somebody changes it`() {
		val model = open(Notebook())
		model.maker.make()
		Snapshot.sendApplyNotifications()
		assertEquals("made-by-core", model.read(Line.Password))
		assertEquals(NewPasswordStrength.Strong, model.maker.strength)
		model.write(Line.Password, "made-by-me")
		assertNull(model.maker.recipe)
		assertEquals(NewPasswordStrength.Weak, model.maker.strength)
	}

	private fun passkey(id: String) =
		PublicPasskey(-7, "2026-12-01T10:00:00Z", id, publicKey = "", rpId = "shop.example", rpName = "Shop", signCount = 0, transports = emptyList(), userDisplayName = "", userHandle = "", userName = "lena")

	private fun picked(name: String) = NewFile(name, 8, "application/pdf") { 7 }.let { AttachedFile(name = it.name, size = it.size, new = it) }

	@Test
	fun `a new Item does not wait for its files, and what is left can be sent again`() = runTest {
		val core = Notebook().apply { isOnline = false }
		val model = open(core)
		model.write(Line.Title, "Passport")
		model.form.add(picked("one.pdf"))
		model.form.add(picked("two.pdf"))
		assertNull(model.save(listOf("private", "team")))
		assertEquals(Said(R.string.files_left_offline), model.left?.problem)
		assertEquals(2, model.left?.files?.size)
		core.isOnline = true
		assertEquals("new", (model.sendAgain() as Saved.Done).itemId)
		assertEquals(1, core.saved.count { it is RuntimeRequest.CreateItem })
		assertEquals(listOf("one.pdf", "two.pdf"), core.saved.filterIsInstance<RuntimeRequest.UploadAttachment>().map { it.name })
	}

	@Test
	fun `a new Item that is saved does not come back as a new one after a lock, although its file waits`() = runTest {
		val core = Notebook(passport).apply { isOnline = false }
		val model = open(core)
		model.write(Line.Title, "Passport")
		model.form.add(picked("one.pdf"))
		pause()
		assertEquals(DraftPlace.New(ItemCategory.Login), core.draft?.place)
		assertNull(model.save(listOf("private")))
		pause()
		assertEquals("only its file is missing", DraftPlace.Item("new"), core.draft?.place)
		assertEquals("the form for a new one is empty", "", open(core).read(Line.Title))
	}

	private fun stored(name: String) = AttachmentProjection("lena", name, "application/pdf", "2026-12-01T10:00:00Z", 3, "new", name, "lena", "private")

	/** Saves a new Item with these files, and Bittery locks before [arrived] says that the others are there. */
	private suspend fun TestScope.lockWhileSending(core: Notebook, files: List<String>, arrived: Set<String> = emptySet()) {
		val model = open(core)
		model.write(Line.Title, "Passport")
		for (name in files) model.form.add(picked(name))
		core.arrives = arrived
		core.upload = CompletableDeferred()
		val saving = async { model.save(listOf("private")) }
		model.keep()
		core.upload?.complete(RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.Cancelled, "")))
		saving.await()
		core.upload = null
		core.files = arrived.map(::stored)
		core.saved.clear()
	}

	private val passport = PublicItemDraft.Login(PublicLoginItemData(title = "Passport"))

	@Test
	fun `the files of a new Item that a lock has stopped are named until they are here`() = runTest(main) {
		val core = Notebook(passport)
		lockWhileSending(core, listOf("one.pdf", "two.pdf", "three.pdf"), arrived = setOf("one.pdf"))
		assertEquals("new", core.keptForm("lena")?.itemId)

		// Nobody has done anything yet, and Bittery locks once more.
		open(core, "new")
		pause()
		val again = open(core, "new")
		assertEquals(listOf("two.pdf", "three.pdf"), again.missing)
		assertFalse("the rest is saved", again.isChanged)
		assertEquals("Passport", again.read(Line.Title))

		again.form.add(picked("three.pdf"))
		assertEquals(listOf("two.pdf"), again.missing)
		again.form.add(picked("two.pdf"))
		assertTrue(again.missing.isEmpty())
		assertTrue(again.save(listOf("private")) is Saved.Done)
		assertEquals(listOf("three.pdf", "two.pdf"), core.saved.map { (it as RuntimeRequest.UploadAttachment).name })
		pause()
		assertNull(core.draft)
		assertNull(core.keptForm("lena"))
	}

	/** Whoever unlocks sees the form before this phone has heard from the Server. */
	@Test
	fun `a file that turns up while the form is open is not missing any more`() = runTest(main) {
		val core = Notebook(passport)
		lockWhileSending(core, listOf("one.pdf", "two.pdf"))
		val again = open(core, "new")
		core.files = listOf(stored("one.pdf"))
		assertEquals(listOf("two.pdf"), again.missing)
		assertEquals(listOf("one.pdf"), again.form.files.map { it.name.text.toString() })
		assertFalse(again.isChanged)
	}

	@Test
	fun `a new name and a file that somebody has taken away are there again after a lock`() = runTest(main) {
		val core = Notebook(passport)
		core.files = listOf(stored("one.pdf"), stored("two.pdf"))
		val model = open(core, "item")
		model.form.files[0].name.setTextAndPlaceCursorAtEnd("first.pdf")
		model.form.remove(model.form.files[1])
		pause()
		val again = open(core, "item")
		assertEquals("first.pdf", again.form.files[0].name.text.toString())
		assertTrue(again.form.files[1] in again.form.removed)
		assertTrue(again.isChanged && again.missing.isEmpty())
	}

	/** Its answer came after the Lock, so the form could not hear it any more. */
	@Test
	fun `a file that has arrived all the same is not missing`() = runTest(main) {
		val core = Notebook(passport)
		lockWhileSending(core, listOf("one.pdf", "one.pdf"))
		core.files = listOf(stored("one.pdf"))
		assertEquals("only one of them", listOf("one.pdf"), core.keptForm("lena")?.form?.files?.missing)
		core.files += stored("another").copy(name = "one.pdf")
		assertNull(core.keptForm("lena"))
		assertNull(core.draft)
	}

	@Test
	fun `nobody is asked for the files of an Item that is gone or was refused`() = runTest(main) {
		val core = Notebook(passport)
		lockWhileSending(core, listOf("one.pdf"))
		core.isGone = true
		assertNull(core.keptForm("lena"))
		assertNull(core.draft)

		val refusing = Notebook(passport).apply { refusal = RuntimeErrorCode.NotApplied }
		val model = open(refusing)
		model.write(Line.Title, "Passport")
		model.form.add(picked("one.pdf"))
		assertTrue(model.save(listOf("private")) is Saved.NotSaved)
		pause()
		assertNull(refusing.draft)
	}

	@Test
	fun `the files of an Item that has moved are missing in its new Vault`() = runTest(main) {
		val core = Notebook(passport)
		core.files = listOf(stored("one.pdf"))
		val model = open(core, "item")
		model.form.vaultId = "team"
		// The Item has another one with this name.
		model.form.add(picked("one.pdf"))
		core.upload = CompletableDeferred()
		val saving = async { model.save(listOf("private", "team")) }
		model.keep()
		assertEquals(DraftPlace.Item("item"), core.draft?.place)
		assertEquals("team", core.draft?.vaultId)
		val again = open(core, "item")
		assertEquals(listOf("one.pdf"), again.missing)
		assertFalse(again.isChanged)
		core.upload?.complete(RuntimeOutcome.Succeeded(RuntimeResponse.AttachmentUploaded("two", "3")))
		assertTrue(saving.await() is Saved.Done)
		assertNull(core.draft)
	}

	@Test
	fun `whoever only types is there as well`() {
		val core = Notebook()
		val model = open(core)
		model.write(Line.Title, "A long")
		pause()
		model.write(Line.Title, "A long note")
		pause()
		assertEquals(2, core.uses)
	}

	@Test
	fun `an Item for codes cannot lose its key, and nobody is told that it has`() = runTest {
		val core = Notebook(PublicItemDraft.Authenticator(AuthenticatorItemData(title = "Stripe", totpSecret = "")), hasTotp = true)
		val model = open(core, "item")
		assertEquals(KEY, model.read(Line.CodeKey))
		model.write(Line.CodeKey, "")
		assertNull(model.save(listOf("private")))
		assertEquals(Line.CodeKey, model.form.problem)
		assertTrue(core.saved.isEmpty())
	}

	@Test
	fun `a new Item that is refused while its file waits was not saved, now and with another try`() = runTest {
		val core = Notebook().apply { refusal = RuntimeErrorCode.NotApplied }
		fun new() = open(core).apply {
			write(Line.Title, "Passport")
			form.add(picked("one.pdf"))
		}
		assertTrue((new().save(listOf("private")) as Saved.NotSaved).hadFiles)
		core.refusal = null
		core.isOnline = false
		val later = new()
		assertNull(later.save(listOf("private")))
		core.refusal = RuntimeErrorCode.NotApplied
		assertTrue("sending it again can never help", later.sendAgain() is Saved.NotSaved)
		core.refusal = RuntimeErrorCode.AuthorityMissing
		assertTrue(new().save(listOf("private")) is Saved.NotSaved)
	}

	@Test
	fun `a file that is stored already is not sent twice when the form has to stay`() = runTest {
		val core = Notebook(PublicItemDraft.Login(login))
		val model = open(core, "item")
		model.form.add(picked("one.pdf"))
		assertTrue(model.isChanged)
		model.save(listOf("private", "team"))
		assertFalse(model.isChanged)
		model.form.files.single().name.setTextAndPlaceCursorAtEnd("other.pdf")
		model.save(listOf("private", "team"))
		assertEquals(
			listOf(RuntimeRequest.UploadAttachment("lena", "application/pdf", "8", itemId = "item", name = "one.pdf"), RuntimeRequest.RenameAttachment("lena", "one.pdf", "other.pdf")),
			core.saved,
		)
	}

	@Test
	fun `no file is changed while a line cannot be saved`() = runTest {
		val core = Notebook(PublicItemDraft.Login(login))
		val model = open(core, "item")
		model.form.add(picked("one.pdf"))
		model.write(Line.Title, " ")
		assertNull(model.save(listOf("private", "team")))
		assertEquals(Line.Title, model.form.problem)
		assertTrue(core.saved.isEmpty())
		model.write(Line.Title, "GitLab")
		model.save(listOf("private", "team"))
		assertEquals(listOf(true, false), core.saved.map { it is RuntimeRequest.UploadAttachment })
	}
}
