package com.bittery.mobile.ui.team

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.TeamMemberAccess
import com.bittery.mobile.core.protocol.TeamMemberDevice
import com.bittery.mobile.core.protocol.TeamMemberShareLinkStatus
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.TeamPageRole
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultRole
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.ManyChoiceSheet
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Segmented
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.items.BackButton
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.sharing.openedWord
import com.bittery.mobile.ui.sharing.validUntil
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.vaults.MemberRole
import com.bittery.mobile.ui.vaults.RemoveFromVault
import com.bittery.mobile.ui.vaults.VaultDeeds
import com.bittery.mobile.ui.vaults.WhatLeavingMeans
import com.bittery.mobile.ui.vaults.firstNameOf
import com.bittery.mobile.ui.vaults.isManaged
import com.bittery.mobile.ui.vaults.isShared
import java.time.OffsetDateTime

/** What somebody may do in the Team, and which Vaults this person shares with them. */
@Composable
fun PersonScreen(core: CoreClient, model: TeamViewModel, person: TeamPageMember, places: ItemPlacesProjection, deeds: VaultDeeds, accountId: String, onBack: () -> Unit) {
	val page = model.page ?: return
	val isMe = person.userId == page.user.id
	val canRemove = page.canManage && !isMe && person.role != TeamPageRole.Owner
	val canLeave = isMe && person.role != TeamPageRole.Owner
	// Owners and admins see where somebody is signed in, and all of their Vaults.
	val access = if (page.canManage && !isMe) readAccess(model, person) else null
	var isLeaving by remember { mutableStateOf(false) }
	FormFrame(button = if (isMe) null else ({ GiveVaults(person, places, deeds, accountId) })) {
		BackButton(onBack)
		Row(Modifier.padding(top = 4.dp, bottom = 6.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
			Avatar(person.name, size = 48.dp, style = Type.row)
			Column {
				Text(person.name, Modifier.semantics { heading() }, style = Type.title)
				Text(person.email, color = look.inkQuiet, style = Type.small)
			}
		}
		if (!isMe)
			NameAbove(stringResource(R.string.person_role)) {
				if (page.canManage && person.role != TeamPageRole.Owner)
					Segmented(
						listOf(false to stringResource(R.string.team_role_member), true to stringResource(R.string.team_role_admin)),
						person.role == TeamPageRole.Admin,
						{ isAdmin -> if (isAdmin != (person.role == TeamPageRole.Admin)) model.changeRole(person, isAdmin) },
					)
				else Text(stringResource(person.role.label), Modifier.padding(vertical = 8.dp))
				Text(
					stringResource(if (person.role == TeamPageRole.Member) R.string.person_role_member_text else R.string.person_role_admin_text),
					Modifier.padding(top = 6.dp),
					look.inkQuiet,
					style = Type.tiny,
				)
			}
		PersonVaults(model, person, places.vaults, access?.value, deeds, accountId)
		if (access != null) Activity(access)
		if (!isMe) Foldable(stringResource(R.string.key_words_of_person), stringResource(R.string.key_words_show)) { PersonWords(core, accountId, person) }
		if (canRemove || canLeave)
			Button(
				stringResource(if (canLeave) R.string.team_leave else R.string.person_remove),
				{ isLeaving = true },
				Modifier.offset(x = (-12).dp),
				ButtonKind.QuietDanger,
			)
	}
	if (!isLeaving) return
	if (isMe) LeaveQuestion(model, page.team?.name.orEmpty()) { isLeaving = false }
	else RemoveQuestion(model, person, places.vaults, onRemoved = onBack) { isLeaving = false }
}

/** What the Server says about a person, for whoever may see it. */
private class Access(val isKnown: Boolean, val value: TeamMemberAccess?)

@Composable
private fun readAccess(model: TeamViewModel, person: TeamPageMember): Access {
	val access by produceState(Access(false, null), person.userId, model.page) { value = Access(true, model.readAccess(person.userId) ?: value.value) }
	return access
}

@Composable
private fun Line(sign: @Composable () -> Unit, name: String, detail: String? = null, end: @Composable () -> Unit = {}) =
	Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
		sign()
		Column(Modifier.weight(1f)) {
			Text(name, overflow = TextOverflow.Ellipsis, maxLines = 2)
			if (detail != null) Text(detail, color = look.inkQuiet, style = Type.small)
		}
		end()
	}

/** Every Vault of a person: the ones that both see, the ones they wait for, and the ones only they see. */
@Composable
private fun PersonVaults(model: TeamViewModel, person: TeamPageMember, vaults: List<VaultProjection>, access: TeamMemberAccess?, deeds: VaultDeeds, accountId: String) {
	val shared = vaults.sharedWith(person.userId)
	val waiting = person.wishesIn(vaults)
	val hidden = access?.vaults.orEmpty().filter { one -> vaults.none { it.vaultId == one.id } }
	var leftId by remember { mutableStateOf<String?>(null) }
	NameAbove(stringResource(R.string.vaults)) {
		for ((vault, member) in shared) Line({ VaultSign(vault) }, vault.name) { MemberRole(vault, member, accountId, deeds) { leftId = vault.vaultId } }
		for (wish in waiting)
			Line({ vaults.find { it.vaultId == wish.vaultId }?.let { VaultSign(it) } }, wish.name) {
				Text("${stringResource(wish.role.label)}, ${stringResource(R.string.person_vault_waits)}", color = look.inkQuiet, style = Type.small)
				SignButton(R.drawable.lucide_x, stringResource(R.string.person_vault_not_give, wish.name), { model.dismiss(person, wish) }, Modifier.offset(x = 14.dp))
			}
		for (one in hidden)
			Line({ Sign(R.drawable.lucide_folder, size = 16.dp, tint = look.inkQuiet) }, one.name, stringResource(R.string.person_vault_hidden)) {
				Text(stringResource(one.role.label), color = look.inkQuiet, style = Type.small)
			}
		if (shared.isEmpty() && waiting.isEmpty() && hidden.isEmpty()) Text(stringResource(R.string.person_no_vault), Modifier.padding(vertical = 10.dp), look.inkQuiet)
	}
	shared.find { it.first.vaultId == leftId }?.let { (vault, member) -> RemoveFromVault(model, vault, member, accountId, deeds) { leftId = null } }
}

/** Where somebody is signed in and which links they have open. Only to look at. */
@Composable
private fun Activity(access: Access) {
	val nothingYet = if (access.value != null) null else if (access.isKnown) stringResource(R.string.person_unknown) else " "
	val devices = access.value?.devices.orEmpty().sortedByDescending { OffsetDateTime.parse(it.lastActiveAt) }
	val last = devices.firstOrNull()?.let { agoOf(it.lastActiveAt) }
	Foldable(
		stringResource(R.string.devices),
		nothingYet
			?: when {
				last == null -> stringResource(R.string.person_no_device)
				devices.size == 1 -> stringResource(R.string.person_one_device, last)
				else -> stringResource(R.string.person_devices, devices.size, last)
			},
		if (devices.isEmpty()) null
		else ({
			for (device in devices)
				Line({ Sign(R.drawable.lucide_laptop, size = 16.dp, tint = look.inkQuiet) }, nameOf(device), stringResource(R.string.device_last, agoOf(device.lastActiveAt)))
		}),
	)
	val links = access.value?.shareLinks.orEmpty().filter { it.status == TeamMemberShareLinkStatus.Active && !it.isExpired }
	Foldable(
		stringResource(R.string.person_links),
		nothingYet
			?: when (links.size) {
				0 -> stringResource(R.string.person_no_link)
				1 -> stringResource(R.string.person_one_link)
				else -> stringResource(R.string.person_link_count, links.size)
			},
		if (links.isEmpty()) null
		else ({
			for (link in links) {
				val who = link.allowedEmail?.let { stringResource(R.string.share_only, it) } ?: stringResource(R.string.share_anyone)
				Line({ Sign(R.drawable.lucide_link, size = 16.dp, tint = look.inkQuiet) }, who, "${validUntil(link.expiresAt)}, ${openedWord(link.accessCount.toInt())}")
			}
		}),
	)
}

/** The name somebody gave it. Until then the Server calls it "Firefox on Windows", in English only. */
@Composable
private fun nameOf(device: TeamMemberDevice): String {
	val (browser, system) = device.browserName to device.osName
	if (browser != null && system != null && device.deviceName == "$browser on $system") return stringResource(R.string.device_software, browser, system)
	return device.deviceName?.ifEmpty { null } ?: stringResource(R.string.device_unnamed)
}

/** Gives a person what they wait for, and more Vaults that they do not have. */
@Composable
private fun GiveVaults(person: TeamPageMember, places: ItemPlacesProjection, deeds: VaultDeeds, accountId: String) {
	var isChoosing by remember { mutableStateOf(false) }
	val waiting = person.wishesIn(places.vaults)
	val more = places.vaults.filter { vault -> vault.isShared && vault.isManaged && vault.members.none { it.userId == person.userId } && waiting.none { it.vaultId == vault.vaultId } }
	val busy = if (deeds.isBusy(person.userId)) stringResource(R.string.access_giving) else null
	Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
		if (more.isNotEmpty())
			Button(stringResource(R.string.person_give_vaults), { isChoosing = true }, Modifier.weight(1f), size = ButtonSize.Wide, sign = R.drawable.lucide_plus, busy = busy.takeIf { waiting.isEmpty() })
		if (waiting.isNotEmpty())
			Button(stringResource(R.string.access_give), { deeds.give(accountId, listOf(person), waiting) }, Modifier.weight(1f), ButtonKind.Main, ButtonSize.Wide, busy = busy)
	}
	if (isChoosing)
		ManyChoiceSheet(
			stringResource(R.string.person_which_vaults, firstNameOf(person.name)),
			more.map { vault -> Choice(vault.vaultId, vault.name, alias = vault.shortForm) { VaultSign(vault) } },
			emptyList(),
			onApply = { chosen ->
				val vaults = more.filter { it.vaultId in chosen }
				if (vaults.isNotEmpty()) deeds.give(accountId, listOf(person), vaults.map { NamedVaultAccess(name = it.name, role = VaultRole.Member, vaultId = it.vaultId) })
			},
			onLeave = { isChoosing = false },
			ask = stringResource(R.string.vault_find),
			apply = stringResource(R.string.person_give),
		)
}

/** Takes the Team and all its Vaults from a person. */
@Composable
private fun RemoveQuestion(model: TeamViewModel, person: TeamPageMember, all: List<VaultProjection>, onRemoved: () -> Unit, onLeave: () -> Unit) {
	val name = firstNameOf(person.name)
	val vaults = all.sharedWith(person.userId).map { it.first }
	var isLocked by remember { mutableStateOf(false) }
	Question(
		stringResource(R.string.person_remove_question, name),
		stringResource(R.string.members_remove, name),
		onConfirm = {
			model.remove(person, person.canBeLocked && isLocked, vaults) { isDone ->
				onLeave()
				if (isDone) onRemoved()
			}
		},
		onLeave,
		cancel = stringResource(R.string.cancel),
		isDangerous = true,
		busy = if (model.isBusy(person.userId)) stringResource(R.string.members_removing) else null,
	) {
		val access =
			if (vaults.isEmpty()) stringResource(R.string.person_remove_sessions, name)
			else stringResource(R.string.person_remove_access, name, LocalResources.current.peopleWord(vaults.map { it.name }, 3))
		WhatLeavingMeans(model, name, access, vaults.map { it.vaultId })
		if (person.canBeLocked)
			Row(Modifier.fillMaxWidth().toggleable(isLocked, role = Role.Switch) { isLocked = it }, Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
				Column(Modifier.weight(1f)) {
					Text(stringResource(R.string.account_lock), style = Type.row.medium)
					Text(stringResource(R.string.account_lock_text, name), color = look.inkSoft, style = Type.small)
				}
				Switch(isLocked)
			}
	}
}

/** Leaving signs the person out everywhere, and then this page is gone. */
@Composable
private fun LeaveQuestion(model: TeamViewModel, team: String, onLeave: () -> Unit) =
	Question(
		stringResource(R.string.team_leave_question, team),
		stringResource(R.string.team_leave),
		onConfirm = { model.leave(onLeave) },
		onLeave,
		cancel = stringResource(R.string.cancel),
		text = stringResource(R.string.team_leave_text),
		isDangerous = true,
		busy = if (model.isBusy(TeamViewModel.ITSELF)) stringResource(R.string.team_leaving) else null,
	)
