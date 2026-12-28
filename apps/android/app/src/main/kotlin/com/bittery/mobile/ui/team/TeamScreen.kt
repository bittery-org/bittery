package com.bittery.mobile.ui.team

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.items.LocalDesktopServer
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.InvitationStatus
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.TeamPageData
import com.bittery.mobile.core.protocol.TeamPageDetails
import com.bittery.mobile.core.protocol.TeamPageInvitation
import com.bittery.mobile.core.protocol.TeamPageLockedAccount
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.TeamRole
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.EmptyPlace
import com.bittery.mobile.ui.components.LoadingRows
import com.bittery.mobile.ui.components.PaperRow
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Trouble
import com.bittery.mobile.ui.components.vaultPicture
import com.bittery.mobile.ui.items.GroupWord
import com.bittery.mobile.ui.items.aboveDock
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.VaultDeeds
import com.bittery.mobile.ui.vaults.isManaged
import com.bittery.mobile.ui.vaults.isShared
import java.time.OffsetDateTime

/** With more people somebody looks for a name. */
private const val MANY = 8

/** The ways from the Team to its own pages, and what happens outside of them. */
interface TeamWays {
	fun invite()

	fun open(person: TeamPageMember)

	fun openTeam()

	fun openVaults(invitation: TeamPageInvitation)

	/** An Invitation opens the Team for whoever has its link. */
	fun copyLink(link: String)
}

/** Everybody in the Team, and whoever is invited. */
@Composable
fun TeamScreen(core: CoreClient, model: TeamViewModel, vaults: List<VaultProjection>, deeds: VaultDeeds, accountId: String, ways: TeamWays, formerMembers: @Composable () -> Unit) {
	// It names the Vaults that somebody waits for, so it is asked again when this phone shows other ones.
	LaunchedEffect(vaults.map { it.vaultId to it.members.size }) { model.load() }
	val page = model.page
	val problem = model.problem
	when {
		page != null -> Team(core, page, model, vaults, deeds, accountId, ways, formerMembers)
		problem != null -> ServerTrouble(problem, model::load)
		else ->
			Column {
				Title(null)
				LoadingRows(Modifier.padding(horizontal = 16.dp).surface(Shapes.box, look.paper, look.shadowPaper))
			}
	}
}

@Composable
private fun Title(onInvite: (() -> Unit)?) =
	FlowRow(Modifier.fillMaxWidth().padding(start = Sizes.spacingInset, top = 12.dp, bottom = 8.dp).heightIn(min = 48.dp), Arrangement.SpaceBetween, itemVerticalAlignment = Alignment.CenterVertically) {
		Text(stringResource(R.string.nav_item_team), Modifier.semantics { heading() }, style = Type.title)
		if (onInvite != null) Button(stringResource(R.string.invite_person), onInvite, sign = R.drawable.lucide_user_plus)
	}

/** For a page that only the Server can fill. It never shows an answer that nobody has given. */
@Composable
private fun ServerTrouble(problem: RuntimeErrorCode, onRetry: () -> Unit) {
	val isOffline = problem == RuntimeErrorCode.ConnectionRequired || problem == RuntimeErrorCode.RetryableTransport
	Column(Modifier.padding(horizontal = 16.dp)) {
		Title(null)
		Trouble(
			if (isOffline) R.drawable.lucide_wifi_off else R.drawable.lucide_circle_alert,
			stringResource(if (isOffline) R.string.server_needed else R.string.server_strange),
			stringResource(if (isOffline) R.string.server_needed_text else R.string.server_strange_text),
		) {
			Button(stringResource(R.string.try_again), onRetry, size = ButtonSize.Big, sign = R.drawable.lucide_refresh_cw)
		}
	}
}

@Composable
private fun Team(core: CoreClient, page: TeamPageData, model: TeamViewModel, vaults: List<VaultProjection>, deeds: VaultDeeds, accountId: String, ways: TeamWays, formerMembers: @Composable () -> Unit) {
	val team = page.team
	val canInvite = page.canManage && !LocalDesktopServer.current
	val isAlone = page.members.size + page.invitations.size < 2
	val people =
		remember(page.members) {
			val inOrder = if (page.members.size > MANY) page.members.sortedBy { it.name.lowercase() } else page.members.sortedBy { OffsetDateTime.parse(it.joinedAt) }
			inOrder.sortedByDescending { it.userId == page.user.id }
		}
	LazyColumn(Modifier.fillMaxSize(), contentPadding = aboveDock) {
		item(key = "title") { Title(if (canInvite && !isAlone) ways::invite else null) }
		for (person in people.filter { it.wishesIn(vaults).isNotEmpty() })
			item(key = "new ${person.userId}") { Newcomer(person, vaults, core, deeds, accountId, Modifier.padding(bottom = 12.dp)) }
		item(key = "former") { Column { formerMembers() } }
		itemsIndexed(people, key = { _, person -> person.userId }) { index, person ->
			PaperRow(index == 0, index == people.lastIndex) { PersonRow(person, person.userId == page.user.id, vaults) { ways.open(person) } }
		}
		if (isAlone)
			item(key = "alone") {
				EmptyPlace(stringResource(R.string.team_alone), stringResource(R.string.team_alone_text), Modifier.padding(top = 20.dp), hasPeople = true) {
					if (canInvite) Button(stringResource(R.string.invite_person), ways::invite, kind = ButtonKind.Main, size = ButtonSize.Big, sign = R.drawable.lucide_user_plus)
				}
			}
		if (team == null || !page.canManage) return@LazyColumn
		invitations(page.invitations, model, vaults, ways)
		item(key = "team word") { GroupWord(stringResource(R.string.team_itself)) }
		item(key = "team") { PaperRow(isFirst = true, isLast = true) { TeamRow(team, ways::openTeam) } }
		lockedAccounts(page.lockedAccounts, model)
	}
}

/** One line of the paper: a picture, two lines of words, and something at the end. */
@Composable
private fun PersonLine(
	name: String,
	detail: String,
	onClick: (() -> Unit)?,
	picture: @Composable () -> Unit,
	/** Behind the name, quiet. */
	mark: String? = null,
	below: (@Composable () -> Unit)? = null,
	end: @Composable () -> Unit = {},
) {
	Row(
		Modifier.fillMaxWidth()
			.then(if (onClick == null) Modifier else Modifier.clickable(role = Role.Button, onClick = onClick))
			.heightIn(min = Sizes.spacingRow)
			.padding(horizontal = Sizes.spacingInset, vertical = 6.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
	) {
		Box(Modifier.padding(top = 6.dp)) { picture() }
		Column(Modifier.weight(1f)) {
			val quiet = SpanStyle(look.inkQuiet, Type.small.fontSize, Type.small.quiet.fontWeight)
			Text(
				buildAnnotatedString {
					append(name)
					if (mark != null) withStyle(quiet) { append("  $mark") }
				},
				overflow = TextOverflow.Ellipsis,
				maxLines = 2,
				style = Type.row.medium,
			)
			Text(detail, color = look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = if (below == null) 2 else 3, style = Type.small)
			below?.invoke()
		}
		end()
	}
}

@Composable
private fun PersonRow(person: TeamPageMember, isMe: Boolean, vaults: List<VaultProjection>, onOpen: () -> Unit) {
	val count = vaults.sharedWith(person.userId).size
	val waiting = person.wishesIn(vaults).size
	val word =
		when {
			count > 1 -> stringResource(R.string.person_vaults, count)
			count == 1 -> stringResource(R.string.person_one_vault)
			waiting > 1 -> stringResource(R.string.person_vaults_wait, waiting)
			waiting == 1 -> stringResource(R.string.person_one_vault_waits)
			else -> stringResource(R.string.person_no_vaults)
		}
	val role = person.role.takeIf { it != TeamRole.Member }?.let { stringResource(it.label) }
	PersonLine(
		person.name,
		person.email,
		onOpen,
		{ Avatar(person.name) },
		mark = listOfNotNull(if (isMe) stringResource(R.string.members_me) else null, role).joinToString("  ").ifEmpty { null },
	) {
		Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
			Text(word, color = look.inkQuiet, style = Type.small)
			Sign(R.drawable.lucide_chevron_right, size = 14.dp, tint = look.inkQuiet)
		}
	}
}

@Composable
private fun TeamRow(team: TeamPageDetails, onOpen: () -> Unit) =
	PersonLine(team.name, stringResource(R.string.team_itself_text), onOpen, { TeamPicture(team.name, vaultPicture(team.imageUrl)) }) {
		Sign(R.drawable.lucide_chevron_right, Modifier.padding(top = 6.dp), 14.dp, look.inkQuiet)
	}

/** Whoever has not answered yet, or said no. */
private fun LazyListScope.invitations(all: List<TeamPageInvitation>, model: TeamViewModel, vaults: List<VaultProjection>, ways: TeamWays) {
	if (all.isEmpty()) return
	item(key = "invited") { GroupWord(stringResource(R.string.invitations_open)) }
	itemsIndexed(all, key = { _, invitation -> invitation.id }) { index, invitation ->
		PaperRow(index == 0, index == all.lastIndex) { InvitationRow(invitation, model, vaults, ways) }
	}
}

@Composable
private fun InvitationRow(invitation: TeamPageInvitation, model: TeamViewModel, vaults: List<VaultProjection>, ways: TeamWays) {
	var isWithdrawing by remember { mutableStateOf(false) }
	val hasDeclined = invitation.status == InvitationStatus.Declined
	val day = dayOf(invitation.expiresAt)
	val state =
		when {
			hasDeclined -> stringResource(R.string.invitation_declined)
			OffsetDateTime.parse(invitation.expiresAt).isBefore(OffsetDateTime.now()) -> stringResource(R.string.invitation_was_until, day)
			else -> stringResource(R.string.invitation_until, day)
		}
	val isBusy = model.isBusy(invitation.id)
	PersonLine(
		invitation.email,
		"${stringResource(invitation.role.label)}, $state",
		onClick = null,
		{ Avatar(invitation.email, sign = R.drawable.lucide_mail) },
		below = {
			Row(Modifier.fillMaxWidth().offset(x = (-12).dp), verticalAlignment = Alignment.CenterVertically) {
				FlowRow(Modifier.weight(1f)) {
					if (!hasDeclined && vaults.any { it.isShared && it.isManaged })
						Button(
							when (val count = invitation.vaults.count { wish -> vaults.any { it.vaultId == wish.vaultId } }) {
								0 -> stringResource(R.string.person_give_vaults)
								1 -> stringResource(R.string.person_one_vault)
								else -> stringResource(R.string.person_vaults, count)
							},
							{ ways.openVaults(invitation) },
							kind = ButtonKind.Quiet,
						)
					if (!hasDeclined && !LocalDesktopServer.current)
						Button(stringResource(R.string.invitation_new_link), { model.renew(invitation, ways::copyLink) }, kind = ButtonKind.Quiet, isEnabled = !isBusy)
				}
				SignButton(
					R.drawable.lucide_x,
					stringResource(if (hasDeclined) R.string.invitation_remove_for else R.string.invitation_withdraw_for, invitation.email),
					{ if (hasDeclined) model.withdraw(invitation, isSaid = false) else isWithdrawing = true },
					Modifier.offset(x = 24.dp),
				)
			}
		},
	)
	if (isWithdrawing)
		Question(
			stringResource(R.string.invitation_withdraw_question),
			stringResource(R.string.invitation_withdraw),
			onConfirm = { model.withdraw(invitation, isSaid = true) { isWithdrawing = false } },
			onLeave = { isWithdrawing = false },
			cancel = stringResource(R.string.cancel),
			text = stringResource(R.string.invitation_withdraw_text, invitation.email),
			isDangerous = true,
			busy = if (isBusy) stringResource(R.string.invitation_withdrawing) else null,
		)
}

/** Whoever was removed and can no longer sign in. Unlocking does not bring them back into the Team. */
private fun LazyListScope.lockedAccounts(all: List<TeamPageLockedAccount>, model: TeamViewModel) {
	if (all.isEmpty()) return
	item(key = "locked") { GroupWord(stringResource(R.string.accounts_locked)) }
	itemsIndexed(all, key = { _, account -> "locked ${account.userId}" }) { index, account ->
		PaperRow(index == 0, index == all.lastIndex) {
			PersonLine(
				account.name,
				account.email,
				onClick = null,
				{ Avatar(account.name) },
				below = {
					Text(stringResource(R.string.account_locked_by, account.lockedBy, dayOf(account.lockedAt, hasYear = true)), color = look.inkSoft, style = Type.small)
					Button(stringResource(R.string.account_unlock), { model.unlock(account) }, Modifier.offset(x = (-12).dp), ButtonKind.Quiet, isEnabled = !model.isBusy(account.userId))
				},
			)
		}
	}
}
