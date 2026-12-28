package com.bittery.mobile.ui.sharing

import androidx.annotation.StringRes
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.CreateShareDraft
import com.bittery.mobile.core.protocol.ErrorCode
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.OpenedItem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.ServerSearch
import com.bittery.mobile.core.protocol.ShareExpiration
import com.bittery.mobile.core.protocol.ShareLinkAccessMode
import com.bittery.mobile.core.protocol.ShareRefusal
import com.bittery.mobile.ui.text
import java.time.OffsetDateTime
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** Each gets a link of its own, and the Server makes 50 a day for one person. */
const val MOST_ADDRESSES = 20

val EMAIL = Regex("[^\\s@<>]+@[^\\s@<>]+\\.[^\\s@.<>]+")

/**
 * The addresses in what somebody has written or pasted, and the rest of it: separated by commas, spaces or lines, and also
 * like mail programs write them, "Lisa Ohm <lisa@example.org>".
 */
fun addressesIn(text: String): Pair<List<String>, List<String>> {
	val found = mutableListOf<String>()
	val rest = mutableListOf<String>()
	/** Takes the addresses out of these words, and answers with the others. */
	fun others(words: List<String>): List<String> {
		val (right, wrong) = words.partition { EMAIL.matches(it.bare()) }
		found += right.map { it.bare().lowercase() }
		return wrong
	}
	fun words(part: String) = part.split(Regex("[\\s,]+")).filter(String::isNotEmpty)
	// In quotes before a bracket stands a name. Where semicolons separate people, a comma belongs to it too.
	for (person in text.replace(Regex("\"[^\"]*\"(?=\\s*<)"), " ").split(if (';' in text) ';' else ',', '\n', '\t')) {
		val left = mutableListOf<String>()
		var end = 0
		for (bracket in Regex("<([^<>]*)>").findAll(person)) {
			// The name of whoever is in the bracket. An address that is not right yet is none.
			val name = others(words(person.substring(end, bracket.range.first)))
			val inside = bracket.groupValues[1].trim()
			left += if (inside.isEmpty()) name + bracket.value else name.filter { '@' in it } + others(listOf(inside))
			end = bracket.range.last + 1
		}
		left += others(words(person.substring(end)))
		if (left.isNotEmpty()) rest += left.joinToString(" ")
	}
	return found.distinct() to rest
}

private fun String.bare() = replace(Regex("^\"?(mailto:)?|\"$", RegexOption.IGNORE_CASE), "")

/** One link for one person, or one for anybody who has it. Nothing else in Bittery knows it. */
data class MadeLink(
	/** Whom it is for, or nothing if anybody may open it. */
	val email: String?,
	val url: String? = null,
	val endsAt: OffsetDateTime? = null,
	/** Why there is none. */
	@StringRes val problem: Int? = null,
	val isCopied: Boolean = false,
)

/** What holds for all links of one go. The Server got exactly this, whatever somebody changes later. */
class ShareTerms(val expiresIn: ShareExpiration, val hasCode: Boolean, val isOnce: Boolean, val isNamed: Boolean)

/** Hands an Item to somebody without Bittery. The links go with the page, because nobody shows them again. */
class ShareViewModel(private val core: CoreClient, private val accountId: String, private val itemId: String, serverUrl: String) : ViewModel() {
	val item: StateFlow<OpenedItem?> =
		core.observeOpen(ObservationRequest.OpenItem(accountId, itemId))
			.map { (it as RuntimeProjection.OpenItem?)?.value?.item }
			// Somebody may delete it meanwhile, and the links on this page are shown only once.
			.filterNotNull()
			.stateIn(viewModelScope, SharingStarted.Eagerly, null)

	val earlier = ItemLinks(core, accountId, itemId, viewModelScope)

	var isForPeople by mutableStateOf(false)
	val addresses = mutableStateListOf<String>()

	/** The address that somebody is writing. */
	val address = TextFieldState()

	@get:StringRes
	var addressProblem by mutableStateOf<Int?>(null)
		private set

	var time by mutableStateOf(ShareTime.Week)
	var isOnce by mutableStateOf(false)
	var isNamed by mutableStateOf(true)
	private var wantsCode by mutableStateOf(false)

	/** An Item that is nothing but a code has nothing else to share. */
	val isOnlyCode get() = item.value?.listed?.category == ItemCategory.Authenticator
	var hasCode
		get() = isOnlyCode || wantsCode
		set(isWanted) {
			wantsCode = isWanted
		}

	var isCreating by mutableStateOf(false)
		private set

	/** Whom the links are for that are being made. */
	var asked by mutableStateOf(emptyList<String?>())
		private set

	@get:StringRes
	var problem by mutableStateOf<Int?>(null)
		private set

	/** Empty until there is one. */
	val links = mutableStateListOf<MadeLink>()

	/** Of the links on this page. */
	var terms by mutableStateOf<ShareTerms?>(null)
		private set

	/** Without an answer both are there, and whatever needs mail says itself that it does not work. */
	var sendsMail by mutableStateOf(true)
		private set

	init {
		viewModelScope.launch {
			// The person agreed to this address when they signed in.
			val answer = core.answer(RuntimeRequest.FindServer(serverUrl, insecureTransportConfirmed = true)) as? RuntimeResponse.ServerSearched
			(answer?.answer as? ServerSearch.Found)?.let { sendsMail = it.sendsMail }
			if (!sendsMail) isForPeople = false
		}
		viewModelScope.launch { snapshotFlow { address.text.toString() }.drop(1).collect { addressProblem = null } }
	}

	/** Takes what is written into the list. Answers whether everything in it was an address. */
	fun takeAddress(): Boolean {
		val (right, wrong) = addressesIn(address.text.toString())
		val all = (addresses + right).distinct()
		addresses.clear()
		addresses += all.take(MOST_ADDRESSES)
		val rest = wrong + all.drop(MOST_ADDRESSES)
		if (rest.isEmpty()) address.clearText() else address.setTextAndPlaceCursorAtEnd(rest.joinToString(", "))
		addressProblem =
			when {
				wrong.isNotEmpty() -> R.string.form_problem_email
				rest.isNotEmpty() -> R.string.share_too_many
				else -> null
			}
		return rest.isEmpty()
	}

	fun create() {
		if (isCreating) return
		if (isForPeople && !takeAddress()) return
		if (isForPeople && addresses.isEmpty()) {
			addressProblem = R.string.form_problem_email
			return
		}
		val people = if (isForPeople) addresses.toList() else listOf(null)
		val terms = ShareTerms(time.expires, hasCode, isOnce, isNamed)
		this.terms = terms
		asked = people
		isCreating = true
		problem = null
		viewModelScope.launch {
			val made = mutableListOf<MadeLink>()
			var stop: Int? = null
			for (email in people) {
				val link = stop?.let { MadeLink(email, problem = it) } ?: make(email, terms).also { (made, isFinal) -> if (isFinal) stop = made.problem }.first
				made += link
			}
			if (made.none { it.url != null }) problem = made.first().problem else links += made
			isCreating = false
		}
	}

	/** Tries the one that did not work again. */
	fun retry(email: String?) {
		val terms = terms ?: return
		viewModelScope.launch {
			change(email) { MadeLink(email) }
			val link = make(email, terms).first
			change(email) { link }
		}
	}

	fun markCopied(emails: List<String?>) = emails.forEach { email -> change(email) { it.copy(isCopied = true) } }

	private fun change(email: String?, how: (MadeLink) -> MadeLink) {
		val at = links.indexOfFirst { it.email == email }
		if (at >= 0) links[at] = how(links[at])
	}

	/** Also says whether the others would fail for the same reason. */
	private suspend fun make(email: String?, terms: ShareTerms): Pair<MadeLink, Boolean> {
		val draft =
			CreateShareDraft(
				accessMode = if (email == null) ShareLinkAccessMode.Anyone else ShareLinkAccessMode.EmailRestricted,
				allowedEmail = email,
				expiresIn = terms.expiresIn,
				includeOneTimeSecret = terms.hasCode,
				isOneTimeUse = terms.isOnce,
				showSenderName = terms.isNamed,
			)
		fun not(@StringRes why: Int, isFinal: Boolean = true) = MadeLink(email, problem = why) to isFinal
		return when (val outcome = core.request(RuntimeRequest.CreateShare(accountId, draft, itemId))) {
			is RuntimeOutcome.Succeeded ->
				when (val answer = outcome.value) {
					is RuntimeResponse.ShareLinkCreated -> MadeLink(email, answer.link.shareUrl, OffsetDateTime.parse(answer.link.expiresAt)) to false
					is RuntimeResponse.ShareLinkRefused -> not(if (answer.reason == ShareRefusal.ReadOnly) R.string.error_read_only else R.string.mobile_error_gone)
					else -> not(R.string.mobile_error_unexpected)
				}
			is RuntimeOutcome.Failed ->
				if (outcome.value.teamPageProblem?.code == ErrorCode.ShareLinksDisabled) not(R.string.share_admin_disabled)
				else when (val code = outcome.value.code) {
					RuntimeErrorCode.NotApplied -> not(R.string.share_change_refused)
					// Core has asked three times by then. The Server may have made a link that nobody has now.
					RuntimeErrorCode.OutcomeUnknown, RuntimeErrorCode.ConnectionRequired -> not(R.string.share_needs_server)
					else -> not(code.text, isFinal = code == RuntimeErrorCode.RateLimited)
				}
		}
	}
}
