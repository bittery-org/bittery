package com.bittery.mobile.ui.team

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.NamedVaultAccess
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.vaults.VaultDeeds
import com.bittery.mobile.ui.vaults.firstNameOf

/**
 * What a person still waits for. The answer of a moment ago may name a Vault that they have by now, or one
 * that Travel mode hides.
 */
fun TeamPageMember.wishesIn(vaults: List<VaultProjection>): List<NamedVaultAccess> =
	waitingVaults.filter { wish -> vaults.any { vault -> vault.vaultId == wish.vaultId && vault.members.none { it.userId == userId } } }

private fun wish(person: TeamPageMember, vault: NamedVaultAccess) = "${person.userId}/${vault.vaultId}"

/** What the Team wants from somebody, on their first page. */
@Composable
fun TeamToday(core: CoreClient, model: TeamViewModel, vaults: List<VaultProjection>, deeds: VaultDeeds, accountId: String, onTeam: () -> Unit) {
	LaunchedEffect(vaults.map { it.vaultId to it.members.size }) {
		model.load()
		model.loadInvitations()
	}
	val page = model.page
	val memory = deeds.memoryOf(accountId)
	val people = page?.members.orEmpty().filter { person -> person.wishesIn(vaults).any { !memory.isHidden(wish(person, it)) } }
	if (people.isEmpty() && model.invitations.isEmpty() && (page?.team?.waitingVaultCount ?: 0) == 0L) return
	Column(Modifier.padding(top = 8.dp), Arrangement.spacedBy(12.dp)) {
		for (invitation in model.invitations)
			Notice(
				R.drawable.lucide_user_plus,
				stringResource(R.string.invitation_to, invitation.teamName),
				stringResource(R.string.invitation_from, invitation.invitedBy, dayOf(invitation.expiresAt)),
			) {
				val isEnabled = !model.isBusy(invitation.id)
				Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
					Button(stringResource(R.string.auth_invite_action_decline), { model.answer(invitation, isAccepted = false) }, Modifier.weight(1f), size = ButtonSize.Wide, isEnabled = isEnabled)
					Button(stringResource(R.string.dashboard_pending_action_accept), { model.answer(invitation, isAccepted = true) }, Modifier.weight(1f), ButtonKind.Main, ButtonSize.Wide, isEnabled = isEnabled)
				}
			}
		val hide = { memory.hide(people.flatMap { person -> person.wishesIn(vaults).map { wish(person, it) } }) }
		if (people.size == 1) Newcomer(people.single(), vaults, core, deeds, accountId, onHide = hide)
		else if (people.size > 1)
			Notice(R.drawable.lucide_user_plus, stringResource(R.string.newcomers_wait, LocalResources.current.peopleWord(people.map { firstNameOf(it.name) }, 3)), null, onHide = hide) {
				Button(stringResource(R.string.newcomers_look), onTeam, kind = ButtonKind.Main, size = ButtonSize.Wide)
			}
		page?.team?.let { team ->
			val name = team.invitedBy?.let(::firstNameOf) ?: stringResource(R.string.somebody_in_team)
			when (val count = team.waitingVaultCount.toInt()) {
				0 -> Unit
				1 -> Notice(R.drawable.lucide_clock, stringResource(R.string.own_wait_one, name), null)
				else -> Notice(R.drawable.lucide_clock, stringResource(R.string.own_wait, name, count), null)
			}
		}
	}
}

/** "Karla is here": who it is, what they wait for, and one button that gives them all of it. */
@Composable
fun Newcomer(
	person: TeamPageMember,
	vaults: List<VaultProjection>,
	core: CoreClient,
	deeds: VaultDeeds,
	accountId: String,
	modifier: Modifier = Modifier,
	onHide: (() -> Unit)? = null,
) {
	val wishes = person.wishesIn(vaults)
	val name = firstNameOf(person.name)
	Notice(
		R.drawable.lucide_user_plus,
		if (wishes.size == 1) stringResource(R.string.newcomer_one, name, wishes.single().name) else stringResource(R.string.newcomer, name, wishes.size),
		person.email,
		modifier,
		onHide,
		content = {
			FlowRow(Modifier.padding(top = 6.dp), Arrangement.spacedBy(16.dp), Arrangement.spacedBy(4.dp)) {
				for (wish in wishes)
					Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
						vaults.find { it.vaultId == wish.vaultId }?.let { VaultSign(it) }
						Text(wish.name, style = Type.small)
						Text(stringResource(wish.role.label), color = look.inkQuiet, style = Type.small)
					}
			}
			Unfolding(stringResource(R.string.key_words_of, name)) { PersonWords(core, accountId, person) }
		},
	) {
		Button(
			stringResource(R.string.access_give),
			{ deeds.give(accountId, listOf(person), wishes) },
			Modifier.fillMaxWidth(),
			ButtonKind.Main,
			ButtonSize.Wide,
			busy = if (deeds.isBusy(person.userId)) stringResource(R.string.access_giving) else null,
		)
	}
}
