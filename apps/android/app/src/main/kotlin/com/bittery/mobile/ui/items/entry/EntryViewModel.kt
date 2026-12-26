package com.bittery.mobile.ui.items.entry

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.failure
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.DraftPlace
import com.bittery.mobile.core.protocol.EditableItemDraft
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ItemDraftField
import com.bittery.mobile.core.protocol.ItemEditGuard
import com.bittery.mobile.core.protocol.ItemSuggestions
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.PublicItemDraft
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.WordLanguage
import com.bittery.mobile.core.protocol.WrittenLine
import com.bittery.mobile.platform.fileSize
import com.bittery.mobile.platform.save
import com.bittery.mobile.ui.Said
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.of
import com.bittery.mobile.ui.items.OpenItem
import com.bittery.mobile.ui.kit.codeOf
import com.bittery.mobile.ui.root.open
import com.bittery.mobile.ui.settings.shownName
import com.bittery.mobile.ui.said
import com.bittery.mobile.ui.text
import java.util.Locale
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json

/** The Item is saved, and these files of it are not. Nobody should find that out later. */
class FilesLeft(val item: Saved.Done, val files: List<AttachedFile>, val problem: Said, val isSending: Boolean = false)

/** How saving ended. */
sealed interface Saved {
	class Done(val itemId: String, val title: String) : Saved

	/** Somebody else changed the Item meanwhile. Core keeps what was written, and the person decides. */
	class NotSaved(
		val itemId: String,
		/** Somebody has to choose them again. */
		val hadFiles: Boolean = false,
	) : Saved

	/** The Item is where somebody has put it, and [count] of its files are not. The form stays for them. */
	class FilesMissing(val title: String, val count: Int, val text: Said) : Saved

	/** Nothing is saved, and the form stays with everything in it. */
	class Problem(val text: Said) : Saved
}

/** Nobody waits for each letter. */
private const val PAUSE_MS = 1_000L

/** Core shows an Item in its new Vault at once. */
private const val THERE_WITHIN_MS = 5_000L

/**
 * The form of one Item. It keeps the Item as it was when the form opened, because what somebody writes
 * belongs to that, whatever happens to the Item meanwhile.
 */
class EntryViewModel(
	private val core: CoreClient,
	private val accountId: String,
	/** Nothing for a new one. */
	private val itemId: String?,
	/** What somebody was looking for and did not find. */
	title: String,
	vaultId: String?,
	/** Whoever this is mostly holds the card as well. */
	private val ownName: String,
	locale: Locale,
) : ViewModel() {
	val isNew = itemId == null
	val dates = DateWriting(locale)
	val form = EntryForm(ItemCategory.Login, vaultId)
	val maker =
		PasswordMaker(core, accountId, viewModelScope, form.text(Line.Password), if (locale.language == Locale.GERMAN.language) WordLanguage.De else WordLanguage.En)

	/** The Item as it was. */
	private var before by mutableStateOf<OpenedItem?>(null)
	private var start: EditableItemDraft = nothingOf(ItemCategory.Login)
	private var first by mutableStateOf(form.draft(start, dates))
	private var firstVaultId by mutableStateOf(vaultId)

	/** Where the Item went with this form, when only its files are missing there. */
	private var movedTo: String? = null

	val listed: ListedItem? get() = before?.listed

	/** `false` until the Item is there. */
	val isOpen get() = isNew || before != null

	/** How many Items in this Vault have the name of a new one already. */
	var twins by mutableStateOf(0)
		private set

	/** The addresses that somebody signs in with most. */
	var usernames by mutableStateOf<List<String>>(emptyList())
		private set

	var isSaving by mutableStateOf(false)
		private set

	var left by mutableStateOf<FilesLeft?>(null)
		private set

	/** Core has all that somebody wrote, so nothing of it is a draft any more. Files may still be on their way. */
	private var isTaken by mutableStateOf(false)

	/** They have arrived as well, or never will. */
	private var isDone by mutableStateOf(false)

	/** What a new one has become. */
	private var savedId: String? = null

	private val areFilesChanged
		get() = form.files.any(::isFileChanged)

	private val hasNewFiles
		get() = form.files.any { it.new != null }

	private fun isFileChanged(file: AttachedFile) = file.new != null || file in form.removed || file.name.text.toString() != namesBefore[file.id]

	/** Somebody had chosen these before Bittery locked, and only they can do it again. */
	private var lost by mutableStateOf<List<String>>(emptyList())

	/** The ones of them that they have not chosen again. */
	val missing by derivedStateOf { lost.without(newNames) }

	private val newNames get() = form.files.filter { it.new != null }.map { it.shownName }

	private val removedPasskeys get() = form.passkeys.filter { it in form.removed }.map { it.credentialId }

	/** Whether somebody would lose something. An empty line that they opened is nothing yet. */
	val isChanged by derivedStateOf { areFilesChanged || isRewritten }

	private val isRewritten by derivedStateOf { isOpen && (form.vaultId != firstVaultId || removedPasskeys.isNotEmpty() || hasLeftover || form.draft(start, dates) != first) }

	/** A new Item needs at least a name, or a card its number. */
	val isNothingYet by derivedStateOf {
		isNew && form.text(Line.Title).text.isBlank() && form.text(Line.CardNumber).text.isEmpty()
	}

	private var namesBefore = emptyMap<String, String>()

	/** What Core said about a line. Whatever else stands there was written by the person, and it stays. */
	private val guessed = mutableMapOf<Line, String>()

	/** The name that a website in the line for the name stands for. */
	private var nameOfWebsite: String? = null

	private suspend fun open(itemId: String) {
		val opened = read(itemId) { true }
		val key = if (opened.content.hasTotp) core.answer(RuntimeRequest.ItemTotpKey(accountId, itemId)) as? RuntimeResponse.ItemTotpKey else null
		begin(opened, opened.content.data.editable(key?.key))
	}

	private fun begin(opened: OpenedItem, draft: EditableItemDraft) {
		start = draft
		form.vaultId = opened.content.vaultId
		firstVaultId = opened.content.vaultId
		beginWith(start)
		namesBefore = opened.content.attachments.associate { it.attachmentId to it.name }
		form.files += opened.content.attachments.map { AttachedFile(it.attachmentId, it.name, it.fileSize.toLong()) }
		for (passkey in (opened.content.data as? PublicItemDraft.Login)?.data?.passkeys.orEmpty())
			form.passkeys += KnownPasskey(passkey.credentialId, passkey.rpName.ifEmpty { passkey.rpId }, passkey.userName)
		before = opened
	}

	private fun goOn(kept: KeptForm) {
		kept.written?.run {
			if (before != null) begin(before, start) else choose(form.category)
			this@EntryViewModel.form.goOn(form)
		}
		for (file in form.files.toList())
			if (file.id in kept.files.removed) form.remove(file) else kept.files.renamed[file.id]?.let(file.name::setTextAndPlaceCursorAtEnd)
		lost = kept.files.missing
	}

	/** What was on its way when Bittery locked can have arrived all the same, and this phone hears of it a moment later. */
	private suspend fun followArrivals(itemId: String) =
		core.observeOpen(ObservationRequest.OpenItem(accountId, itemId)).collect { projection ->
			val now = (projection as RuntimeProjection.OpenItem?)?.value?.item?.content?.attachments.orEmpty()
			val arrived = now.filter { it.attachmentId !in namesBefore }
			// The form notes itself what it sends.
			if (isSaving || arrived.isEmpty()) return@collect
			lost = lost.without(arrived.map { it.name })
			namesBefore = namesBefore + arrived.associate { it.attachmentId to it.name }
			form.files += arrived.map { AttachedFile(it.attachmentId, it.name, it.fileSize.toLong()) }
		}

	/** Hands Core what somebody writes, a moment after they have paused, so that a Lock takes nothing away. */
	private suspend fun keepOverLock() =
		snapshotFlow { toKeep() }.collectLatest {
			delay(PAUSE_MS)
			keep()
		}

	/**
	 * Also at once when somebody leaves the app, before Core may lock it, and as long as it is being saved: a Lock ends a
	 * file on its way, and only the person can choose it again. One after the other, so that the newest stays.
	 */
	suspend fun keep(): Unit = keeping.withLock {
		keepNow()
		// Android tells the window of a touch, but not of a key on the screen. A file that has arrived is none.
		if (isChanged && !isSaving && left == null) core.answer(RuntimeRequest.RecordActivity(accountId))
	}

	/** It only helps. The form works without it. */
	private suspend fun keepNow() {
		val now = toKeep()
		val place = (savedId ?: itemId)?.let(DraftPlace::Item) ?: DraftPlace.New(form.category)
		if (now != null) core.answer(RuntimeRequest.KeepDraft(accountId, Json.encodeToString(now), place, form.vaultId.orEmpty()))
		else if (isKept) core.answer(RuntimeRequest.DropDraft(accountId))
		isKept = now != null
	}

	/** Gives Core all that somebody wrote. Nobody keeps a draft meanwhile, or it would come back although it is saved. */
	private suspend fun hand(request: RuntimeRequest?): RuntimeOutcome? = keeping.withLock {
		val outcome = request?.let { core.request(it) }
		val answer = (outcome as? RuntimeOutcome.Succeeded)?.value
		isTaken = answer is RuntimeResponse.Accepted
		isDone = request == null || answer is RuntimeResponse.ItemEditNotSaved
		if (isNew && answer is RuntimeResponse.Accepted) savedId = answer.itemId
		if (isTaken || isDone) {
			// Core has let go of the one for the text by itself.
			isKept = true
			keepNow()
		}
		outcome
	}

	/** Nothing of the form is on its way any more. */
	private suspend fun finish() = keeping.withLock {
		isDone = true
		keepNow()
	}

	private fun toKeep(): KeptForm? {
		if (isDone) return null
		val isWritten = !isTaken && (isRewritten || isNew && isChanged)
		val written = if (isWritten) KeptForm.Written(before, start, form.written()) else null
		val changed = form.files.filter { it.new == null }
		val files =
			KeptForm.Files(
				missing + newNames,
				namesBefore.keys,
				renamed = changed.associate { it.id to it.name.text.toString() }.filter { (id, name) -> name != namesBefore[id] },
				removed = changed.filter { it in form.removed }.map { it.id }.toSet(),
			)
		return KeptForm(written, files).takeUnless { written == null && files.isNothing }
	}

	private val keeping = Mutex()
	private var isKept = false

	private suspend fun read(itemId: String, isMeant: (OpenedItem) -> Boolean) =
		core.observeOpen(ObservationRequest.OpenItem(accountId, itemId)).map { (it as RuntimeProjection.OpenItem?)?.value?.item }.filterNotNull().first(isMeant)

	private fun beginWith(draft: EditableItemDraft) {
		form.turnInto(draft.kind, isNew = false)
		form.fill(draft, dates)
		form.begin()
		first = form.draft(draft, dates)
	}

	/** Right after a sign-in the Vaults come later than the form. Whoever has chosen one keeps it. */
	fun offerVault(vaultId: String) {
		if (!isNew || form.vaultId != null) return
		form.vaultId = vaultId
		firstVaultId = vaultId
		form.isVaultMissing = false
	}

	/** Another kind of Item. What it has no line for waits until somebody changes back. */
	fun choose(kind: ItemCategory) {
		nameOfWebsite = null
		start = nothingOf(kind)
		// The kind alone is nothing that somebody could lose.
		first = EntryForm(kind, null).draft(start, dates)
		form.turnInto(kind)
		if (kind == ItemCategory.CreditCard) form.guess(Line.CardHolder, ownName)
	}

	/** Whether something that the person wrote themselves would not be saved. */
	val hasLeftover by derivedStateOf { form.leftover.any { it !is Line || form.text(it).text.toString() != guessed[it] } }

	/** Lets the name and the website of a new Item complete each other. */
	private fun help() {
		viewModelScope.launch {
			snapshotFlow { Triple(form.vaultId, form.category, form.text(Line.Title).text.toString()) }.collectLatest { (vaultId, category, title) ->
				val answer = vaultId?.let { core.answer(RuntimeRequest.CountTwins(accountId, category, title, it)) }
				twins = (answer as? RuntimeResponse.TwinsCounted)?.count?.toInt() ?: 0
			}
		}
		viewModelScope.launch {
			snapshotFlow { form.vaultId }.collectLatest { usernames = suggestions(null)?.usernames.orEmpty() }
		}
		viewModelScope.launch {
			val changes =
				listOf(Line.Title, Line.Website, Line.CardNumber, Line.FirstName, Line.LastName).map { line ->
					snapshotFlow { form.text(line).text.toString() }.drop(1).map { line to it }
				}
			merge(*changes.toTypedArray()).collectLatest { (line, text) ->
				if (line == Line.Title) nameOfWebsite = null
				if (text == guessed[line]) return@collectLatest
				val written = written(line) ?: return@collectLatest
				val guess = suggestions(written) ?: return@collectLatest
				// It takes the place of the website only once somebody goes on.
				if (written is WrittenLine.LoginTitle) nameOfWebsite = guess.title else form.guess(Line.Title, guess.title)
				form.guess(Line.Website, guess.website)
				form.guess(Line.FirstName, guess.firstName)
				form.guess(Line.LastName, guess.lastName)
			}
		}
	}

	private fun written(line: Line): WrittenLine? {
		fun of(line: Line) = form.text(line).text.toString()
		return when (form.category to line) {
			ItemCategory.Login to Line.Title -> WrittenLine.LoginTitle(of(line))
			ItemCategory.Login to Line.Website -> WrittenLine.Website(of(line))
			ItemCategory.CreditCard to Line.CardNumber -> WrittenLine.CardNumber(of(line))
			ItemCategory.Identity to Line.Title -> WrittenLine.IdentityTitle(of(line))
			ItemCategory.Identity to Line.FirstName,
			ItemCategory.Identity to Line.LastName -> WrittenLine.PersonName(of(Line.FirstName), of(Line.LastName))
			else -> null
		}
	}

	private suspend fun suggestions(written: WrittenLine?): ItemSuggestions? =
		(core.answer(RuntimeRequest.SuggestItemValues(accountId, form.vaultId.orEmpty(), written)) as? RuntimeResponse.ItemValuesSuggested)?.suggestions

	private fun EntryForm.guess(line: Line, text: String?) {
		val now = text(line).text.toString()
		if (text == null || (now.isNotEmpty() && now != guessed[line])) return
		guessed[line] = text
		if (now != text) text(line).setTextAndPlaceCursorAtEnd(text)
	}

	/** Once somebody goes on: a website written as the name is both. */
	fun leaveTitle() {
		val name = nameOfWebsite ?: return
		nameOfWebsite = null
		form.text(Line.Title).setTextAndPlaceCursorAtEnd(name)
	}

	/** From a camera or a clipboard. Answers whether [link] sets up one-time codes. */
	suspend fun readLink(link: String): Boolean {
		val setup = (core.answer(RuntimeRequest.ReadTotpLink(link)) as? RuntimeResponse.TotpLinkRead)?.setup ?: return false
		fun write(line: Line, text: String?) {
			if (!text.isNullOrEmpty()) form.text(line).setTextAndPlaceCursorAtEnd(text)
		}
		if (form.text(Line.Title).text.isEmpty()) write(Line.Title, setup.issuer ?: setup.accountName)
		write(Line.CodeAccount, setup.accountName)
		write(Line.CodeIssuer, setup.issuer)
		write(Line.CodeKey, setup.secret)
		form.code = CodeSettings(setup.algorithm, setup.digits, setup.period)
		if (form.code != CodeSettings()) form.lines += Line.CodeSettings
		if (form.category == ItemCategory.Authenticator && setup.issuer != null && setup.issuer != form.text(Line.Title).text.toString())
			form.lines += Line.CodeIssuer
		return true
	}

	/** `null` when a line is not right yet, or when it is being saved already. [vaultIds] can take the Item. */
	suspend fun save(vaultIds: List<String>): Saved? {
		if (isSaving) return null
		leaveTitle()
		// Somebody else may have deleted it while this form was open. The one that the Item is in says it itself.
		val vaultId = form.vaultId?.takeIf { it in vaultIds || it == before?.content?.vaultId }
		if (vaultId == null) {
			form.isVaultMissing = true
			return null
		}
		// To Core an empty key means that the stored one stays, and here somebody has emptied it.
		if (before != null && form.category == ItemCategory.Authenticator && form.text(Line.CodeKey).text.isBlank()) {
			form.problem = Line.CodeKey
			return null
		}
		isSaving = true
		try {
			val draft = form.draft(start, dates)
			val opened = before
			val isMoving = opened != null && vaultId != firstVaultId
			if (opened != null && !isMoving && areFilesChanged) {
				// A file that is gone does not come back when Core refuses a line.
				if (draft != first) {
					val fits = core.request(RuntimeRequest.CheckItemDraft(accountId, draft.withoutKnownKey(first), opened.guard ?: return gone))
					if (fits is RuntimeOutcome.Failed) return Saved.Problem(fits.value.said)
					val refused = (fits as RuntimeOutcome.Succeeded).value as? RuntimeResponse.ItemDraftRefused
					if (refused != null) {
						form.problem = refused.field.line
						return null
					}
				}
				changeFiles(opened.content.itemId)?.let { problem ->
					return if (wasRefused(problem.code, opened.content.itemId)) Saved.NotSaved(opened.content.itemId, hasNewFiles) else Saved.Problem(problem.said)
				}
			}
			val outcome =
				hand(
					when {
						opened == null -> RuntimeRequest.CreateItem(accountId, draft, vaultId)
						draft == first && removedPasskeys.isEmpty() -> if (isMoving) RuntimeRequest.MoveItem(accountId, opened.content.itemId, vaultId) else null
						else ->
							RuntimeRequest.UpdateItem(
								accountId = accountId,
								draft = draft.withoutKnownKey(first),
								guard = opened.guard ?: return gone,
								itemId = opened.content.itemId,
								removedPasskeys = removedPasskeys,
								targetVaultId = vaultId.takeIf { isMoving },
							)
					},
				)
			val answer = (outcome as? RuntimeOutcome.Succeeded)?.value
			val title = form.text(Line.Title).text.trim().toString()
			if (answer is RuntimeResponse.Accepted) maker.noteSaved(form.text(Line.Website).text.toString())
			return when {
				outcome is RuntimeOutcome.Failed -> Saved.Problem(outcome.value.said)
				answer is RuntimeResponse.ItemDraftRefused -> {
					form.problem = answer.field.line
					null
				}
				answer is RuntimeResponse.ItemEditNotSaved -> Saved.NotSaved(checkNotNull(opened).content.itemId)
				opened == null -> send(form.files.toList(), Saved.Done((answer as RuntimeResponse.Accepted).itemId, title))
				!isMoving || !areFilesChanged -> Saved.Done(opened.content.itemId, title).also { finish() }
				else -> {
					// It is there with all that somebody wrote, and that is not sent again. Its files follow, so nobody
					// in the Vault that it has left gets to see them.
					form.passkeys.removeAll { it in form.removed }
					first = draft
					firstVaultId = vaultId
					movedTo = vaultId
					// The Server may have refused it by now, and then it never gets there.
					val there = withTimeoutOrNull(THERE_WITHIN_MS) { read(opened.content.itemId) { it.content.vaultId == vaultId } }
					before = there ?: return Saved.NotSaved(opened.content.itemId, hasNewFiles).also { finish() }
					val problem = changeFiles(opened.content.itemId)
					when {
						problem == null -> Saved.Done(opened.content.itemId, title).also { finish() }
						wasRefused(problem.code, opened.content.itemId) -> Saved.NotSaved(opened.content.itemId, hasNewFiles).also { finish() }
						else -> {
							// Whoever goes on writing here has something new to lose.
							isTaken = false
							Saved.FilesMissing(title, form.files.count(::isFileChanged), problem.said)
						}
					}
				}
			}
		} finally {
			isSaving = false
		}
	}

	/**
	 * Files need the Server, the rest does not, and Core changes no file while an edit of the Item waits to
	 * be sent. So they go first, unless the Item goes to another Vault. The form knows what is done already, whatever becomes of the rest.
	 */
	private suspend fun changeFiles(itemId: String): RuntimeError? {
		for (file in form.files.toList()) {
			val name = file.name.text.trim().toString()
			val before = namesBefore[file.id]
			when {
				file in form.removed -> {
					core.request(RuntimeRequest.DeleteAttachment(accountId = accountId, attachmentId = file.id, vaultId = movedTo)).failure?.let { return it }
					form.removed -= file
					form.files -= file
				}
				file.new != null -> {
					val outcome = upload(itemId, file)
					val id = ((outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.AttachmentUploaded)?.attachmentId
					if (id == null) return outcome.failure ?: RuntimeError(RuntimeErrorCode.InvariantViolation, "")
					noteArrival(file, id)
				}
				name.isNotEmpty() && name != before -> {
					core.request(RuntimeRequest.RenameAttachment(accountId = accountId, attachmentId = file.id, name = name, vaultId = movedTo)).failure?.let { return it }
					namesBefore = namesBefore + (file.id to name)
				}
			}
		}
		return null
	}

	/**
	 * Whether the Server has refused the move by now. Then trying again can never help, and what somebody wrote is among
	 * the changes that were not saved.
	 */
	private suspend fun wasRefused(problem: RuntimeErrorCode, itemId: String): Boolean {
		val vaultId = movedTo ?: return false
		if (problem == RuntimeErrorCode.NotApplied) return true
		// A file that is gone is told in the same way, so only the Item itself can say it.
		return problem == RuntimeErrorCode.AuthorityMissing && current(itemId)?.content?.vaultId != vaultId
	}

	private suspend fun current(itemId: String) =
		(core.observeOpen(ObservationRequest.OpenItem(accountId, itemId)).filterNotNull().firstOrNull() as RuntimeProjection.OpenItem?)?.value?.item

	/** The Item does not wait for its files. Whatever does not arrive stays here for another try. */
	private suspend fun send(files: List<AttachedFile>, item: Saved.Done): Saved? {
		files.forEachIndexed { index, file ->
			val outcome = upload(item.itemId, file)
			val uploaded = (outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.AttachmentUploaded
			if (uploaded != null) return@forEachIndexed noteArrival(file, uploaded.attachmentId)
			val failure = outcome.failure ?: RuntimeError(RuntimeErrorCode.InvariantViolation, "")
			val code = failure.code
			// The Server has refused the Item itself, so no file can ever get to it.
			if (code == RuntimeErrorCode.NotApplied || code == RuntimeErrorCode.AuthorityMissing) return Saved.NotSaved(item.itemId, hadFiles = true).also { finish() }
			val isUnreachable = code == RuntimeErrorCode.ConnectionRequired || code == RuntimeErrorCode.RetryableTransport
			left = FilesLeft(item, files.drop(index), if (isUnreachable) Said(R.string.files_left_offline) else failure.said)
			return null
		}
		finish()
		return item
	}

	private fun noteArrival(file: AttachedFile, id: String) {
		namesBefore = namesBefore + (id to file.shownName)
		form.files[form.files.indexOf(file)] = AttachedFile(id, file.shownName, file.size)
	}

	suspend fun sendAgain(): Saved? {
		val now = left?.takeIf { !it.isSending } ?: return null
		left = FilesLeft(now.item, now.files, now.problem, isSending = true)
		return send(now.files, now.item)
	}

	private suspend fun upload(itemId: String, file: AttachedFile): RuntimeOutcome {
		val new = checkNotNull(file.new)
		val opened = new.open() ?: return unreadable
		return core.request(RuntimeRequest.UploadAttachment(accountId = accountId, contentType = new.type, fileSize = new.size.toString(), itemId = itemId, name = file.shownName, vaultId = movedTo), opened)
	}

	private val AttachedFile.shownName get() = name.text.trim().toString().ifEmpty { new?.name.orEmpty() }

	// Below everything that it needs, because it begins at once.
	init {
		viewModelScope.launch {
			val kept = core.keptForm(accountId)?.takeIf { it.itemId == itemId }
			if (itemId != null && kept?.form?.written == null) open(itemId)
			if (kept != null) goOn(kept.form)
			if (isNew) help()
			if (isNew && kept == null) form.text(Line.Title).setTextAndPlaceCursorAtEnd(title)
			isKept = kept != null
			if (itemId != null && lost.isNotEmpty()) launch { followArrivals(itemId) }
			keepOverLock()
		}
		viewModelScope.launch {
			val changes = Line.entries.map { line -> snapshotFlow { form.text(line).text.toString() }.drop(1).map { line } }
			merge(*changes.toTypedArray()).collect { if (form.problem == it) form.problem = null }
		}
		viewModelScope.launch {
			// A link for an authenticator, pasted in the place of the key.
			snapshotFlow { form.text(Line.CodeKey).text.toString() }.collectLatest { if (it.contains("://")) readLink(it) }
		}
	}

	override fun onCleared() = form.forget()

	private companion object {
		val unreadable = RuntimeOutcome.Failed(RuntimeError(RuntimeErrorCode.SourceFailure, ""))
		val gone = Saved.Problem(Said(RuntimeErrorCode.AuthorityMissing.text))
		val OpenedItem.guard: ItemEditGuard? get() = content.editGuard
	}
}

private val ItemDraftField.line
	get() =
		when (this) {
			ItemDraftField.Title -> Line.Title
			ItemDraftField.CardNumber -> Line.CardNumber
			ItemDraftField.ExpiryDate -> Line.CardExpiry
			ItemDraftField.DateOfBirth -> Line.Birthday
			ItemDraftField.TotpSecret -> Line.CodeKey
		}
