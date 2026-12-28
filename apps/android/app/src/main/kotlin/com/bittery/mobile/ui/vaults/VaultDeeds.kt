package com.bittery.mobile.ui.vaults

import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.problem
import com.bittery.mobile.core.protocol.CreateVaultType
import com.bittery.mobile.core.protocol.GivenAccess
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.VaultAccess
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.core.protocol.VaultTextPatch
import com.bittery.mobile.platform.OwnPicture
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.text
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

data class VaultLook(val name: String, val icon: String, val color: VaultColor? = null, val shortForm: String = "")

/** Items that nobody could open after a new key. [answer] says whether they are left behind. */
class Unreadable(val count: Int, val answer: (leave: Boolean) -> Unit)

/** What somebody does with a whole Vault. It lives above the pages, which are often gone before the answer is there. */
class VaultDeeds(
	private val core: CoreClient,
	private val scope: CoroutineScope,
	private val messages: Messages,
	private val words: Words,
	private val kept: KeptNotes,
) {
	private val busy = mutableStateMapOf<String, Unit>()
	private val memories = mutableMapOf<String, VaultMemory>()

	fun memoryOf(accountId: String) = memories.getOrPut(accountId) { VaultMemory(kept, accountId) }

	/** Whether something is going on with this Vault or this person. */
	fun isBusy(id: String) = id in busy

	var unreadable by mutableStateOf<Unreadable?>(null)
		private set

	/** Answers with the ID of the new Vault. Core has it at once, and the picture and the people follow when the Server has it too. */
	suspend fun make(accountId: String, look: VaultLook, picture: OwnPicture? = null, people: List<TeamPageMember> = emptyList()): String? {
		val type = if (people.isEmpty()) CreateVaultType.Personal else CreateVaultType.Shared
		val request = RuntimeRequest.CreateVault(accountId = accountId, name = look.name, icon = look.icon, color = look.color, shortForm = look.shortForm.ifEmpty { null }, vaultType = type)
		val vaultId = (answerTo(accountId, request) as? RuntimeResponse.VaultCreationAccepted)?.vaultId ?: return null
		if (picture != null || people.isNotEmpty())
			scope.launch {
				if (picture != null) sendFirst(accountId, vaultId, picture)
				if (people.isNotEmpty()) giveNow(accountId, people, listOf(NamedVaultAccess(name = look.name, role = VaultRole.Member, vaultId = vaultId)))
			}
		return vaultId
	}

	/** One of which somebody has written only the name, on the way to something else. */
	suspend fun make(accountId: String, name: String): String? {
		val icon = (answerTo(accountId, RuntimeRequest.SuggestVaultIcon(name)) as? RuntimeResponse.VaultIconSuggested)?.icon ?: return null
		return make(accountId, VaultLook(name, icon))?.also { say(accountId, words.get(R.string.vault_made_for_you, name)) }
	}

	private suspend fun sendFirst(accountId: String, vaultId: String, picture: OwnPicture) {
		val outcome = core.request(RuntimeRequest.SetVaultImage(accountId = accountId, image = picture.asText(), vaultId = vaultId))
		if (outcome is RuntimeOutcome.Failed && outcome.value.code != RuntimeErrorCode.Cancelled) say(accountId, words.get(R.string.vault_no_picture), isProblem = true)
	}

	/**
	 * The picture needs the Server and may be refused. It goes first, so that a refusal leaves the whole Vault
	 * as it was. Everything else may wait for a connection.
	 */
	suspend fun change(accountId: String, vault: VaultProjection, look: VaultLook, picture: OwnPicture?, isPictureGone: Boolean): Boolean {
		val vaultId = vault.vaultId
		if (picture != null) answerTo(accountId, RuntimeRequest.SetVaultImage(accountId = accountId, image = picture.asText(), vaultId = vaultId)) ?: return false
		else if (isPictureGone) answerTo(accountId, RuntimeRequest.RemoveVaultImage(accountId, vaultId)) ?: return false
		val before = VaultLook(vault.name, vault.icon ?: "folder", vault.color, vault.shortForm.orEmpty())
		if (look != before)
			answerTo(
				accountId,
				RuntimeRequest.UpdateVault(
					accountId = accountId,
					vaultId = vaultId,
					name = look.name.takeIf { it != before.name },
					icon = if (look.icon == before.icon) VaultTextPatch.Unchanged else VaultTextPatch.Set(look.icon),
					color = look.color.takeIf { it != before.color },
					shortForm =
						when (look.shortForm) {
							before.shortForm -> VaultTextPatch.Unchanged
							"" -> VaultTextPatch.Clear
							else -> VaultTextPatch.Set(look.shortForm)
						},
				),
			) ?: return false
		say(accountId, words.get(R.string.item_changes_saved))
		return true
	}

	/** Every person gets every Vault. */
	fun give(accountId: String, people: List<TeamPageMember>, vaults: List<NamedVaultAccess>) = run(people.map { it.userId }) { giveNow(accountId, people, vaults) }

	private suspend fun giveNow(accountId: String, people: List<TeamPageMember>, vaults: List<NamedVaultAccess>) {
		val request = RuntimeRequest.GiveAccess(accountId = accountId, userIds = people.map { it.userId }, vaults = vaults.map { VaultAccess(role = it.role, vaultId = it.vaultId) })
		val results = (answerTo(accountId, request) as? RuntimeResponse.AccessGiven)?.results ?: return
		val (given, refused) = results.partition { it.refused == null }
		fun word(pairs: List<GivenAccess>, @StringRes one: Int, @StringRes many: Int): String {
			val names = people.filter { person -> pairs.any { it.userId == person.userId } }.map { firstNameOf(it.name) }
			val which = vaults.filter { vault -> pairs.any { it.vaultId == vault.vaultId } }.map { it.name }
			val where = if (which.size > 2) words.get(R.string.access_more_vaults, which.size) else words.people(which)
			return words.get(if (names.size == 1) one else many, words.people(names), where)
		}
		val why = refused.firstNotNullOfOrNull { it.refused }
		if (why == null) say(accountId, word(given, R.string.access_given_one, R.string.access_given))
		else say(accountId, "${word(refused, R.string.access_refused_one, R.string.access_refused)}. ${words.get(why.text)}", isProblem = true)
	}

	fun changeRole(accountId: String, vaultId: String, userId: String, role: VaultRole) =
		run(listOf(userId)) { answerTo(accountId, RuntimeRequest.UpdateVaultMemberRole(accountId = accountId, role = role, userId = userId, vaultId = vaultId)) }

	fun remove(accountId: String, vault: VaultProjection, member: VaultMemberProjection, onEnd: () -> Unit) =
		run(listOf(member.userId)) {
			val answer = answerTo(accountId, RuntimeRequest.RemoveVaultMember(accountId = accountId, userId = member.userId, vaultId = vault.vaultId)) as? RuntimeResponse.MemberRemoved
			onEnd()
			if (answer == null) return@run
			val rest =
				when {
					answer.membersChanged -> R.string.members_strangers_first
					answer.vaultIdsDue.isNotEmpty() || answer.vaultsDueForOthers > 0 -> R.string.members_key_due
					else -> null
				}
			val done = words.get(R.string.members_removed, firstNameOf(member.name), vault.name)
			say(accountId, if (rest == null) done else "$done. ${words.get(rest)}")
		}

	/** [onLook] shows who is in the Vault, when somebody has come into it meanwhile. */
	fun replaceKey(accountId: String, vault: VaultProjection, acceptedUnreadable: Long = 0, onLook: () -> Unit) {
		run(listOf(vault.vaultId)) {
			val outcome = core.request(RuntimeRequest.ReplaceVaultKey(acceptedUnreadable = acceptedUnreadable, accountId = accountId, vaultId = vault.vaultId))
			val left = (outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.VaultKeyLeavesUnreadable
			val code = outcome.problem
			when {
				left != null ->
					unreadable =
						Unreadable(left.count.toInt()) { leave ->
							unreadable = null
							if (leave) replaceKey(accountId, vault, left.count, onLook)
						}
				code == null -> say(accountId, words.get(R.string.vault_key_notice_toast_replaced))
				code == RuntimeErrorCode.VaultMembersChanged -> onLook()
				else -> tell(accountId, code)
			}
		}
	}

	fun confirmKey(accountId: String, vault: VaultProjection, keyId: String, onDone: () -> Unit) =
		run(listOf(vault.vaultId)) {
			answerTo(accountId, RuntimeRequest.ConfirmVaultKey(accountId = accountId, keyId = keyId, vaultId = vault.vaultId)) ?: return@run
			memoryOf(accountId).setRefused(keyId, false)
			say(accountId, words.get(R.string.key_talk_confirmed, vault.name))
			onDone()
		}

	/** The person has looked at the list and says that these people belong in the Vault. */
	fun confirmMembers(accountId: String, vault: VaultProjection, people: List<VaultMemberProjection>) =
		run(listOf(vault.vaultId)) { answerTo(accountId, RuntimeRequest.ConfirmVaultMembers(accountId = accountId, userIds = people.map { it.userId }, vaultId = vault.vaultId)) }

	/** From a Vault of one's own to one that others can see, and back while nobody else is in it. */
	fun convert(accountId: String, vault: VaultProjection, isShared: Boolean, onDone: () -> Unit) =
		run(listOf(vault.vaultId)) {
			val type = if (isShared) CreateVaultType.Shared else CreateVaultType.Personal
			answerTo(accountId, RuntimeRequest.ConvertVaultType(accountId = accountId, vaultId = vault.vaultId, vaultType = type)) ?: return@run
			if (!isShared) say(accountId, words.get(R.string.vault_unshared, vault.name))
			onDone()
		}

	/**
	 * What nobody sees in the list goes too: what lies in the Trash, and what does not open here. Nothing when Core
	 * does not know, and then nobody is asked.
	 */
	suspend fun whatGoesWith(accountId: String, vault: VaultProjection): Goes? {
		val counted = answerTo(accountId, RuntimeRequest.CountVaultItems(accountId = accountId, vaultId = vault.vaultId)) as? RuntimeResponse.VaultItemsCounted ?: return null
		val (items, trashed) = counted.items to counted.trashed
		val count = items + trashed
		val what =
			when {
				count == 0L -> words.get(R.string.vault_delete_empty)
				items == 0L -> if (trashed == 1L) words.get(R.string.vault_delete_only_trash_one) else words.get(R.string.vault_delete_only_trash, trashed)
				trashed > 0L -> words.get(R.string.vault_delete_with_trash, count, trashed)
				count == 1L -> words.get(R.string.vault_delete_one)
				else -> words.get(R.string.vault_delete_many, count)
			}
		return Goes(counted, if (count > 0 && vault.peopleCount > 1) words.get(R.string.vault_delete_for_all, what, vault.peopleCount) else "$what.")
	}

	/** Only what the person has read goes. [onRefused] when there is more by now, and then they have to be asked again. */
	fun delete(accountId: String, vault: VaultProjection, goes: Goes, onRefused: () -> Unit, onDone: () -> Unit) =
		run(listOf(vault.vaultId)) {
			val (items, trashed) = goes.counted
			val request = RuntimeRequest.DeleteVault(accountId = accountId, items = items, trashed = trashed, vaultId = vault.vaultId)
			answerTo(accountId, request) ?: return@run onRefused()
			// It is noted here. The Server may only hear of it later, and can still refuse.
			say(accountId, words.get(R.string.vault_will_be_deleted, vault.name))
			onDone()
		}

	/** What goes with a Vault, and the words for it. */
	class Goes(val counted: RuntimeResponse.VaultItemsCounted, val words: String)

	/** Never twice at the same time for the same Vault or person. */
	private fun run(ids: List<String>, work: suspend () -> Unit) {
		if (ids.any(::isBusy)) return
		ids.forEach { busy[it] = Unit }
		scope.launch {
			try {
				work()
			} finally {
				ids.forEach(busy::remove)
			}
		}
	}

	/** `null` when it did not work, and then that is said. */
	private suspend fun answerTo(accountId: String, request: RuntimeRequest): RuntimeResponse? =
		when (val outcome = core.request(request)) {
			is RuntimeOutcome.Succeeded -> outcome.value
			is RuntimeOutcome.Failed -> null.also { tell(accountId, outcome.value.code) }
		}

	private fun tell(accountId: String, code: RuntimeErrorCode) {
		if (code != RuntimeErrorCode.Cancelled) say(accountId, words.get(code.text), isProblem = true)
	}

	private fun say(accountId: String, text: String, isProblem: Boolean = false) = messages.say(Message(text, isProblem, about = setOf(accountId)))

	/** After a Lock. */
	fun forget() {
		unreadable = null
		memories.clear()
	}
}
