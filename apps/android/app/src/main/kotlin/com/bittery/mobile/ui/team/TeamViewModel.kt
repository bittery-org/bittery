package com.bittery.mobile.ui.team

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.MyTeamInvitation
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamMemberAccess
import com.bittery.mobile.core.protocol.TeamPageData
import com.bittery.mobile.core.protocol.TeamPageInvitation
import com.bittery.mobile.core.protocol.TeamPageLockedAccount
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.TeamPageRole
import com.bittery.mobile.core.protocol.TeamRole
import com.bittery.mobile.core.protocol.VaultAccess
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.OwnPicture
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Messages
import com.bittery.mobile.ui.components.foundIn
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.vaults.VaultMemory
import com.bittery.mobile.ui.vaults.firstNameOf
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val MOST_FOUND = 5

/** Owners and admins invite people and remove them. */
val TeamPageData.canManage get() = team?.userRole == TeamPageRole.Owner || team?.userRole == TeamPageRole.Admin

/**
 * The Team as the Server knows it. Without a connection there is none. Nothing tells this phone when others
 * join or leave, so every page that shows it asks again.
 */
class TeamViewModel(
	private val core: CoreClient,
	private val accountId: String,
	private val messages: Messages,
	private val words: Words,
	private val memory: VaultMemory,
) : ViewModel() {
	var page by mutableStateOf<TeamPageData?>(null)
		private set

	/** Why there is none. The last answer stays as long as there was one. */
	var problem by mutableStateOf<RuntimeErrorCode?>(null)
		private set

	/** Teams that wait for an answer of this person. */
	var invitations by mutableStateOf(emptyList<MyTeamInvitation>())
		private set

	private val busy = mutableStateListOf<String>()
	private var loading: Job? = null

	/** Everybody else in it. */
	val others get() = page?.let { page -> page.members.filter { it.userId != page.user.id } }.orEmpty()

	/** Whoever is meant by what somebody searches. One letter alone fits too many. */
	fun found(query: String): List<TeamPageMember> {
		if (query.length < 2) return emptyList()
		return page?.members.orEmpty().filter { foundIn(it.name, query).isNotEmpty() || it.email.startsWith(query, ignoreCase = true) }.take(MOST_FOUND)
	}

	/** Whether something is going on with this person, this Invitation or the Team itself. */
	fun isBusy(id: String) = id in busy

	fun load() {
		loading?.cancel()
		loading =
			viewModelScope.launch {
				when (val outcome = core.request(RuntimeRequest.ReadTeamPage(accountId))) {
					is RuntimeOutcome.Failed -> problem = outcome.value.code
					is RuntimeOutcome.Succeeded -> {
						page = (outcome.value as? RuntimeResponse.TeamPage)?.page
						problem = null
					}
				}
			}
	}

	fun loadInvitations() =
		viewModelScope.launch {
			val answer = core.request(RuntimeRequest.ListMyTeamInvitations(accountId)) as? RuntimeOutcome.Succeeded
			(answer?.value as? RuntimeResponse.MyTeamInvitations)?.let { invitations = it.invitations }
		}

	fun answer(invitation: MyTeamInvitation, isAccepted: Boolean) =
		run(invitation.id) {
			val request =
				if (isAccepted) RuntimeRequest.AcceptMyTeamInvitation(accountId = accountId, invitationId = invitation.id, linkToken = null)
				else RuntimeRequest.DeclineMyTeamInvitation(accountId = accountId, invitationId = invitation.id, linkToken = null)
			when (val answer = answerTo(request, refused = R.string.team_invitation_error_refused.takeIf { isAccepted })) {
				is RuntimeResponse.MyTeamInvitationAccepted -> say(words.get(R.string.dashboard_pending_toast_joined, answer.teamName))
				is RuntimeResponse.MyTeamInvitationAcceptRefreshRequired -> say(words.get(R.string.dashboard_pending_toast_accept_refresh_required, answer.teamName))
				is RuntimeResponse.MyTeamInvitationDeclined -> say(words.get(R.string.dashboard_pending_toast_declined))
				is RuntimeResponse.MyTeamInvitationUncertain -> say(words.get(R.string.dashboard_pending_toast_uncertain), isProblem = true)
				else -> Unit
			}
			loadInvitations()
		}

	fun changeRole(person: TeamPageMember, isAdmin: Boolean) =
		withTeam(person.userId) { teamId ->
			val role = if (isAdmin) TeamRole.Admin else TeamRole.Member
			answerTo(RuntimeRequest.UpdateTeamMemberRole(accountId = accountId, role = role, teamId = teamId, userId = person.userId))
		}

	/** [vaults] are the ones that both see. */
	fun remove(person: TeamPageMember, isLocked: Boolean, vaults: List<VaultProjection>, onEnd: (isDone: Boolean) -> Unit) =
		withTeam(person.userId) { teamId ->
			val request = RuntimeRequest.RemoveTeamMember(accountId = accountId, lockAccount = isLocked, teamId = teamId, userId = person.userId)
			val answer = answerTo(request) as? RuntimeResponse.MemberRemoved
			onEnd(answer != null)
			if (answer == null) return@withTeam
			if (answer.membersChanged) vaults.filter { it.vaultId in answer.vaultIdsDue }.forEach(memory::rememberKnown)
			val rest =
				when {
					answer.membersChanged -> R.string.person_removed_strangers
					answer.vaultIdsDue.isNotEmpty() || answer.vaultsDueForOthers > 0 -> R.string.person_removed_keys_due
					else -> null
				}
			val done = words.get(if (isLocked) R.string.person_removed_locked else R.string.person_removed, firstNameOf(person.name))
			say(if (rest == null) done else "$done. ${words.get(rest)}")
		}

	/** It signs the person out everywhere. */
	fun leave(onEnd: () -> Unit) =
		withTeam(ITSELF) { teamId ->
			answerTo(RuntimeRequest.LeaveTeam(accountId = accountId, teamId = teamId))
			onEnd()
		}

	/** This person does not get the Vault they wait for. */
	fun dismiss(person: TeamPageMember, wish: NamedVaultAccess) =
		withTeam(person.userId) { answerTo(RuntimeRequest.DismissWaitingVault(accountId = accountId, userId = person.userId, vaultId = wish.vaultId)) }

	fun unlock(account: TeamPageLockedAccount) =
		withTeam(account.userId) { teamId ->
			answerTo(RuntimeRequest.UnlockAccount(accountId = accountId, teamId = teamId, userId = account.userId)) ?: return@withTeam
			say(words.get(R.string.account_unlocked, firstNameOf(account.name)))
		}

	/** Answers with the link, or with nothing if there is none. Then that is said. */
	suspend fun invite(email: String, isAdmin: Boolean, vaults: List<NamedVaultAccess>): String? {
		val teamId = page?.team?.id ?: return null
		val role = if (isAdmin) TeamRole.Admin else TeamRole.Member
		val request = RuntimeRequest.CreateTeamInvitation(accountId = accountId, email = email, role = role, teamId = teamId, vaults = vaults.map(::access))
		val answer = answerTo(request, refused = R.string.invite_refused)
		// Also a lost answer may have made one.
		load()
		if (answer is RuntimeResponse.TeamInvitationUncertain) say(words.get(R.string.invite_uncertain), isProblem = true)
		return (answer as? RuntimeResponse.TeamInvitationCreated)?.link
	}

	/** The old link opens nothing any more. */
	fun renew(invitation: TeamPageInvitation, onLink: (link: String) -> Unit) =
		withTeam(invitation.id) { teamId ->
			when (val answer = answerTo(RuntimeRequest.ResendTeamInvitation(accountId = accountId, invitationId = invitation.id, teamId = teamId))) {
				is RuntimeResponse.TeamInvitationResent -> {
					onLink(answer.link)
					say(words.get(R.string.invitation_new_link_copied))
				}
				is RuntimeResponse.TeamInvitationAdminUncertain -> say(words.get(R.string.invitation_unclear), isProblem = true)
				else -> Unit
			}
		}

	/** One that was declined just goes from the list, and nobody has to hear about it. */
	fun withdraw(invitation: TeamPageInvitation, isSaid: Boolean, onEnd: () -> Unit = {}) =
		withTeam(invitation.id) { teamId ->
			val answer = answerTo(RuntimeRequest.CancelTeamInvitation(accountId = accountId, invitationId = invitation.id, teamId = teamId))
			onEnd()
			if (answer is RuntimeResponse.TeamInvitationAdminUncertain) say(words.get(R.string.invitation_unclear), isProblem = true)
			else if (answer != null && isSaid) say(words.get(R.string.invitation_withdrawn))
		}

	fun setVaults(invitation: TeamPageInvitation, vaults: List<NamedVaultAccess>, onDone: () -> Unit) =
		withTeam(invitation.id) { teamId ->
			val request = RuntimeRequest.SetTeamInvitationVaults(accountId = accountId, invitationId = invitation.id, teamId = teamId, vaults = vaults.map(::access))
			answerTo(request) ?: return@withTeam
			onDone()
			say(
				when (vaults.size) {
					0 -> words.get(R.string.invitation_vaults_none)
					1 -> words.get(R.string.invitation_vaults_one)
					else -> words.get(R.string.invitation_vaults_kept, vaults.size)
				},
			)
		}

	/** What the Team is called and how it looks. */
	fun save(name: String, picture: OwnPicture?, isPictureGone: Boolean, onDone: () -> Unit) =
		withTeam(ITSELF) { teamId ->
			if (name != page?.team?.name) answerTo(RuntimeRequest.UpdateTeam(accountId = accountId, name = name, teamId = teamId)) ?: return@withTeam
			if (picture != null) answerTo(RuntimeRequest.SetTeamImage(accountId = accountId, image = picture.asText(), teamId = teamId)) ?: return@withTeam
			else if (isPictureGone) answerTo(RuntimeRequest.RemoveTeamImage(accountId = accountId, teamId = teamId)) ?: return@withTeam
			onDone()
			say(words.get(R.string.team_saved))
		}

	private fun access(wish: NamedVaultAccess) = VaultAccess(role = wish.role, vaultId = wish.vaultId)

	/** How many passwords somebody could see in these Vaults. */
	suspend fun countPasswordsSeen(vaultIds: List<String>): Int {
		val answer = core.request(RuntimeRequest.CountPasswordsSeen(accountId, vaultIds)) as? RuntimeOutcome.Succeeded
		return (answer?.value as? RuntimeResponse.PasswordsSeenCounted)?.count?.toInt() ?: 0
	}

	/** All Vaults, Devices and links of somebody, or nothing when the Server does not say it. */
	suspend fun readAccess(userId: String): TeamMemberAccess? {
		val answer = core.request(RuntimeRequest.ReadTeamMemberAccess(accountId, userId)) as? RuntimeOutcome.Succeeded
		return (answer?.value as? RuntimeResponse.TeamMemberAccessAnswer)?.access
	}

	/** Something that changes the Team. Afterwards it is asked for again, whatever became of it. */
	private fun withTeam(id: String, work: suspend (teamId: String) -> Unit) {
		val teamId = page?.team?.id ?: return
		run(id) {
			try {
				work(teamId)
			} finally {
				load()
			}
		}
	}

	private fun run(id: String, work: suspend () -> Unit) {
		if (isBusy(id)) return
		busy += id
		viewModelScope.launch {
			try {
				work()
			} finally {
				busy -= id
			}
		}
	}

	/** `null` when it did not work, and then that is said. [refused] says more than the code, when the Server did nothing. */
	private suspend fun answerTo(request: RuntimeRequest, refused: Int? = null): RuntimeResponse? =
		when (val outcome = core.request(request)) {
			is RuntimeOutcome.Succeeded -> outcome.value
			is RuntimeOutcome.Failed -> {
				val code = outcome.value.code
				if (code != RuntimeErrorCode.Cancelled) say(words.get(if (code == RuntimeErrorCode.AuthenticationUnavailable && refused != null) refused else code.text), isProblem = true)
				null
			}
		}

	private fun say(text: String, isProblem: Boolean = false) = messages.say(Message(text, isProblem, about = setOf(accountId)))

	companion object {
		/** The Team itself, for [isBusy]. */
		const val ITSELF = "team"
	}
}
