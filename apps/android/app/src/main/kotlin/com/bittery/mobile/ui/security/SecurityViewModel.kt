package com.bittery.mobile.ui.security

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.FormerMember
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.MadePassword
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.PasswordRecipe
import com.bittery.mobile.core.protocol.PasswordReportProjection
import com.bittery.mobile.core.protocol.ReportedPassword
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.platform.save
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.items.pageOf
import com.bittery.mobile.ui.text
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** Which passwords somebody should change, and what is going on with them. It ends with the open Account. */
class SecurityViewModel(private val core: CoreClient, private val accountId: String, private val messages: Messages, private val words: Words) : ViewModel() {
	val report: StateFlow<PasswordReportProjection?> =
		core
			.observeOpen(ObservationRequest.PasswordReport(accountId))
			.map { (it as? RuntimeProjection.PasswordReport)?.value }
			.onEach { if (it != null) lookBack() }
			.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

	/** What Bittery made lately. A website may have one already that its Item has not. */
	private var made by mutableStateOf<List<MadePassword>>(emptyList())
	var isTurningLeaks by mutableStateOf(false)
		private set

	/** It waits on this phone, also after a Lock, until the Item has another password. */
	fun waitingFor(reported: ReportedPassword) = made.find { it.waitsFor == reported.item.itemId }?.password

	suspend fun keep(reported: ReportedPassword, password: String) = noteMade(reported, password, waitsFor = reported.item.itemId)

	/** The website did not take it. */
	suspend fun forget(reported: ReportedPassword, password: String) = noteMade(reported, password, waitsFor = null)

	private suspend fun noteMade(reported: ReportedPassword, password: String, waitsFor: String?) {
		ask(RuntimeRequest.NoteMadePassword(accountId = accountId, address = reported.item.website?.let(::pageOf), password = password, waitsFor = waitsFor))
		lookBack()
	}

	private suspend fun lookBack() {
		val answer = core.request(RuntimeRequest.ReadMadePasswords(accountId)) as? RuntimeOutcome.Succeeded
		made = (answer?.value as? RuntimeResponse.MadePasswords)?.passwords.orEmpty()
	}

	/** Whoever leaves the page with the new password in the clipboard learns that it is still here. */
	fun remindOf(reported: ReportedPassword) {
		if (waitingFor(reported) != null) say(words.get(R.string.change_waits_here))
	}

	suspend fun make(recipe: PasswordRecipe): String? =
		when (val outcome = core.request(RuntimeRequest.MakePassword(recipe))) {
			is RuntimeOutcome.Succeeded -> (outcome.value as RuntimeResponse.PasswordMade).made.password
			is RuntimeOutcome.Failed -> null.also { refuse(outcome.value.code) }
		}

	/** Answers whether it is saved. [others] still have the old one. */
	suspend fun save(reported: ReportedPassword, password: String, others: List<ReportedPassword>): Boolean {
		val isAlsoWeak = report.value?.groupOf(reported.item.itemId)?.isAlsoWeak == true
		return when (val outcome = core.request(RuntimeRequest.SetLoginPassword(accountId = accountId, itemId = reported.item.itemId, password = password))) {
			is RuntimeOutcome.Failed -> false.also { refuse(outcome.value.code) }
			is RuntimeOutcome.Succeeded -> {
				val isSaved = outcome.value is RuntimeResponse.Accepted
				if (isSaved) {
					forget(reported, password)
					say(savedWord(others.map { it.item.title }, isAlsoWeak))
				} else say(words.get(R.string.unsaved_status), isProblem = true)
				isSaved
			}
		}
	}

	private fun savedWord(others: List<String>, isAlsoWeak: Boolean) =
		when {
			others.isEmpty() -> words.get(R.string.change_saved)
			others.size > 1 -> words.get(R.string.change_saved_others, "${others.size}")
			isAlsoWeak -> words.get(R.string.change_saved_other, others.single())
			else -> words.get(R.string.change_saved_both, others.single())
		}

	fun turnLeaks(isOn: Boolean) {
		isTurningLeaks = true
		viewModelScope.launch {
			ask(RuntimeRequest.SetLeakCheck(accountId, isOn))
			isTurningLeaks = false
		}
	}

	/** Somebody took care of it in another way. It can come back, so nobody is asked. */
	fun tickOff(item: ListedItem) {
		viewModelScope.launch {
			if (!note(item, isHandled = true)) return@launch
			val text = words.get(R.string.former_ticked, item.title.ifEmpty { words.get(R.string.untitled) })
			messages.say(Message(text, action = R.string.undo, about = setOf(accountId)) { viewModelScope.launch { note(item, isHandled = false) } })
		}
	}

	private suspend fun note(item: ListedItem, isHandled: Boolean) = ask(RuntimeRequest.NotePasswordHandled(accountId = accountId, isHandled = isHandled, itemId = item.itemId))

	/** Goes for everybody who manages the Vaults, and nobody can bring it back. */
	suspend fun hide(person: FormerMember) = ask(RuntimeRequest.HideFormerMember(accountId, person.userId))

	fun say(text: String, isProblem: Boolean = false) = messages.say(Message(text, isProblem, about = setOf(accountId)))

	private suspend fun ask(request: RuntimeRequest): Boolean {
		val outcome = core.request(request)
		if (outcome is RuntimeOutcome.Failed) refuse(outcome.value.code)
		return outcome is RuntimeOutcome.Succeeded
	}

	private fun refuse(code: RuntimeErrorCode) = say(words.get(code.text), isProblem = true)

	override fun onCleared() {
		made = emptyList()
	}
}

private val PasswordReportProjection.all get() = groups.flatMap { it.passwords } + seen

fun PasswordReportProjection.groupOf(itemId: String) = groups.find { group -> group.passwords.any { it.item.itemId == itemId } }

fun PasswordReportProjection.passwordOf(itemId: String) = all.find { it.item.itemId == itemId }

/** The other Items with the same password. */
fun PasswordReportProjection.alike(reported: ReportedPassword) =
	if (reported.sameAs == null) emptyList()
	else all.filter { it.sameAs == reported.sameAs && it.item.itemId != reported.item.itemId }.distinctBy { it.item.itemId }

/** The one whose former access concerns this Item. */
fun PasswordReportProjection.whoSaw(itemId: String) = formerMembers.find { person -> person.passwords.any { it.itemId == itemId } }
