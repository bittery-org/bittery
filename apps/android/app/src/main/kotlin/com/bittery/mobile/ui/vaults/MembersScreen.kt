package com.bittery.mobile.ui.vaults

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionRole
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.Opener
import com.bittery.mobile.ui.components.Point
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.VaultTile
import com.bittery.mobile.ui.components.vaultPicture
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium

/** From here on people are chosen from a list with a search instead of standing here one by one. */
private const val MANY = 8

class MembersViewModel(private val core: CoreClient, private val accountId: String, private val vaultId: String) : ViewModel() {
	val team = TeamPeople(core, accountId, viewModelScope)

	/** How many passwords somebody in this Vault could see. */
	suspend fun countPasswordsSeen(): Int {
		val answer = core.request(RuntimeRequest.CountPasswordsSeen(accountId, listOf(vaultId))) as? RuntimeOutcome.Succeeded
		return (answer?.value as? RuntimeResponse.PasswordsSeenCounted)?.count?.toInt() ?: 0
	}
}

/** Who sees a Vault, and what each of them may do. */
@Composable
fun MembersScreen(model: MembersViewModel, vault: VaultProjection, accountId: String, deeds: VaultDeeds, onBack: () -> Unit) {
	val canManage = vault.isShared && vault.isManaged
	val strangers = deeds.memory.strangersIn(vault)
	var leaving by remember { mutableStateOf<VaultMemberProjection?>(null) }
	FormFrame(button = { Button(stringResource(R.string.done), onBack, size = ButtonSize.Wide) }) {
		Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
			SignButton(R.drawable.lucide_chevron_left, stringResource(R.string.ui_back), onBack, Modifier.offset(x = (-15).dp), look.ink)
			VaultTile(vault.icon, vault.color, vaultPicture(vault.imageUrl), Modifier.offset(x = (-25).dp), 32.dp)
			Text(
				stringResource(R.string.members_of, vault.name),
				Modifier.offset(x = (-25).dp).semantics { heading() },
				overflow = TextOverflow.Ellipsis,
				maxLines = 2,
				style = Type.lead,
			)
		}
		if (strangers.isNotEmpty())
			Notice(
				R.drawable.lucide_user_plus,
				stringResource(R.string.members_strangers, LocalResources.current.peopleWord(strangers.map { it.name })),
				stringResource(R.string.members_strangers_text),
			) {
				Button(stringResource(R.string.members_strangers_right), { deeds.memory.acceptStrangers(vault.vaultId) }, size = ButtonSize.Wide)
			}
		Column {
			vault.members.forEachIndexed { index, member ->
				PersonLine(member.name, member.email, isFirst = index == 0, isYou = member.isYou, isNew = member in strangers) {
					MemberRole(vault, member, accountId, deeds) { leaving = member }
				}
			}
			if (canManage) Waiting(model.team.all, vault, accountId, deeds)
		}
		if (canManage) Missing(model.team, vault, accountId, deeds)
		if (vault.isOwned && !vault.isShared) OnlyYou(vault, accountId, deeds)
	}
	leaving?.let { member -> RemoveQuestion(model, vault, member, accountId, deeds) { leaving = null } }
}

@Composable
private fun PersonLine(name: String, email: String, isFirst: Boolean, isYou: Boolean = false, isNew: Boolean = false, end: @Composable RowScope.() -> Unit) {
	if (!isFirst) Box(Modifier.fillMaxWidth().height(1.dp).background(look.line))
	Row(Modifier.fillMaxWidth().heightIn(min = Sizes.spacingRow).padding(vertical = 6.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
		Avatar(name)
		Column(Modifier.weight(1f)) {
			val quiet = SpanStyle(look.inkQuiet)
			val fresh = SpanStyle(look.symbol, Type.small.fontSize, FontWeight.Medium)
			Text(
				buildAnnotatedString {
					append(name)
					if (isYou) withStyle(quiet) { append(" " + stringResource(R.string.members_me)) }
					if (isNew) withStyle(fresh) { append(" " + stringResource(R.string.members_stranger)) }
				},
				overflow = TextOverflow.Ellipsis,
				maxLines = 2,
			)
			Text(email, color = look.inkQuiet, overflow = TextOverflow.Ellipsis, maxLines = 2, style = Type.small)
		}
		end()
	}
}

/** Those who wait for this Vault. Somebody who manages it has to give it to them. */
@Composable
private fun Waiting(team: List<TeamPageMember>, vault: VaultProjection, accountId: String, deeds: VaultDeeds) {
	for (person in team) {
		val wish = person.waitingVaults.find { it.vaultId == vault.vaultId } ?: continue
		if (vault.members.any { it.userId == person.userId }) continue
		PersonLine(person.name, stringResource(R.string.person_vault_waits), isFirst = false) {
			Button(
				stringResource(R.string.access_give),
				{ deeds.give(accountId, listOf(person), listOf(wish)) },
				busy = if (deeds.isBusy(person.userId)) stringResource(R.string.access_giving) else null,
			)
		}
	}
}

/** Who is in the Team and not in this Vault. */
@Composable
private fun Missing(team: TeamPeople, vault: VaultProjection, accountId: String, deeds: VaultDeeds) {
	var isChoosing by remember { mutableStateOf(false) }
	if (team.isUnknown) return Text(stringResource(R.string.members_missing_unknown), color = look.inkQuiet, style = Type.small)
	val missing = team.all.filter { person -> vault.members.none { it.userId == person.userId } && person.waitingVaults.none { it.vaultId == vault.vaultId } }
	fun add(people: List<TeamPageMember>) = deeds.give(accountId, people, listOf(NamedVaultAccess(name = vault.name, role = VaultRole.Member, vaultId = vault.vaultId)))
	when {
		missing.isEmpty() -> Unit
		missing.size > MANY -> Button(stringResource(R.string.members_add_people), { isChoosing = true }, sign = R.drawable.lucide_user_plus)
		else ->
			Column {
				Text(stringResource(R.string.members_missing), Modifier.padding(top = 12.dp).semantics { heading() }, look.inkQuiet, style = Type.small)
				missing.forEachIndexed { index, person ->
					PersonLine(person.name, person.email, isFirst = index == 0) {
						Button(
							stringResource(R.string.members_add),
							{ add(listOf(person)) },
							busy = if (deeds.isBusy(person.userId)) stringResource(R.string.members_adding) else null,
						)
					}
				}
			}
	}
	if (isChoosing)
		PeopleSheet(stringResource(R.string.members_who_sees, vault.name), missing, emptyList(), { chosen -> if (chosen.isNotEmpty()) add(missing.filter { it.userId in chosen }) }) {
			isChoosing = false
		}
}

@Composable
private fun OnlyYou(vault: VaultProjection, accountId: String, deeds: VaultDeeds) {
	var isAsking by remember { mutableStateOf(false) }
	Text(stringResource(R.string.members_only_you), Modifier.padding(top = 8.dp), look.inkSoft)
	Button(stringResource(R.string.vault_share), { isAsking = true }, sign = R.drawable.lucide_user_plus)
	if (isAsking) ShareQuestion(vault, accountId, deeds) { isAsking = false }
}

@get:StringRes
private val VaultProjectionRole.label
	get() =
		when (this) {
			VaultProjectionRole.Owner -> R.string.vaults_common_role_owner
			VaultProjectionRole.Admin -> R.string.vaults_common_role_admin
			VaultProjectionRole.Member -> R.string.vaults_common_role_member
			VaultProjectionRole.ReadOnly -> R.string.vaults_common_role_read_only
		}

/** What somebody may do in the Vault. Nobody changes the owner, and admins do not change each other. */
@Composable
private fun MemberRole(vault: VaultProjection, member: VaultMemberProjection, accountId: String, deeds: VaultDeeds, onRemove: () -> Unit) {
	var isChoosing by remember { mutableStateOf(false) }
	val role = stringResource(member.role.label)
	val canChange = !member.isYou && member.role != VaultProjectionRole.Owner && (vault.isOwned || (vault.isManaged && member.role != VaultProjectionRole.Admin))
	if (!canChange) return Text(role, color = look.inkQuiet, style = Type.small)
	val name = firstNameOf(member.name)
	Opener(
		role,
		stringResource(R.string.members_role_of, name, role),
		{ isChoosing = true },
		Modifier.offset(x = 8.dp),
		busy = if (deeds.isBusy(member.userId)) stringResource(R.string.members_role_changing) else null,
		ink = look.inkSoft,
		writing = Type.small.medium,
	)
	if (isChoosing)
		ChoiceSheet(
			member.name,
			listOf(VaultRole.Admin to VaultProjectionRole.Admin, VaultRole.Member to VaultProjectionRole.Member, VaultRole.ReadOnly to VaultProjectionRole.ReadOnly)
				.map { (role, shown) -> Choice(role, stringResource(shown.label)) },
			when (member.role) {
				VaultProjectionRole.Admin -> VaultRole.Admin
				VaultProjectionRole.Member -> VaultRole.Member
				else -> VaultRole.ReadOnly
			},
			onChoose = { deeds.changeRole(accountId, vault.vaultId, member.userId, it) },
			onLeave = { isChoosing = false },
		) {
			SheetEntry(
				R.drawable.lucide_log_out,
				stringResource(R.string.members_remove_from, vault.name),
				{
					isChoosing = false
					onRemove()
				},
				look.dangerInk,
			)
		}
}

@Composable
private fun RemoveQuestion(model: MembersViewModel, vault: VaultProjection, member: VaultMemberProjection, accountId: String, deeds: VaultDeeds, onLeave: () -> Unit) {
	val name = firstNameOf(member.name)
	val seen by produceState(0) { value = model.countPasswordsSeen() }
	Question(
		stringResource(R.string.members_remove_title, name, vault.name),
		stringResource(R.string.members_remove, name),
		onConfirm = { deeds.remove(accountId, vault, member, onLeave) },
		onLeave,
		cancel = stringResource(R.string.cancel),
		isDangerous = true,
		busy = if (deeds.isBusy(member.userId)) stringResource(R.string.members_removing) else null,
	) {
		Point(R.drawable.lucide_log_out, stringResource(R.string.members_remove_at_once), stringResource(R.string.members_remove_at_once_text, name))
		if (seen > 0)
			Point(
				R.drawable.lucide_eye,
				if (seen == 1) stringResource(R.string.members_could_see_one, name) else stringResource(R.string.members_could_see, name, seen),
				stringResource(R.string.members_could_see_text),
			)
	}
}
