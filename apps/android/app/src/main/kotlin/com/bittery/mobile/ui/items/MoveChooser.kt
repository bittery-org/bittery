package com.bittery.mobile.ui.items

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.WritableVaultProjection
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.components.of
import com.bittery.mobile.ui.components.vaultIcon
import com.bittery.mobile.ui.items.entry.isWritable
import com.bittery.mobile.ui.settings.label
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.flow.map

/** The Vault that an Item goes to, also one of another Account that is open here. It goes at once, because it can come back. */
@Composable
fun MoveChooser(
	core: CoreClient,
	deeds: ItemDeeds,
	account: AccountStatus,
	all: List<AccountStatus>,
	item: ListedItem,
	places: ItemPlacesProjection,
	onLeave: () -> Unit,
) {
	val open =
		remember(core) { core.observeOpen(ObservationRequest.WritableVaultCatalog).map { (it as RuntimeProjection.WritableVaultCatalog?)?.value?.vaults.orEmpty() } }
	val writable by open.collectAsStateWithLifecycle(emptyList())
	val elsewhere = writable.mapNotNull { vault -> all.find { it.accountId == vault.accountId && it.accountId != account.accountId }?.let { vault to it.label(all) } }
	val here =
		places.vaults.filter { it.isWritable }.map { vault ->
			val note = if (vault.members.size > 1) stringResource(R.string.vault_people, vault.members.size) else stringResource(R.string.vault_you_alone)
			Choice(vault.vaultId, vault.name, note, vault.shortForm) { VaultSign(vault) }
		}
	val there = elsewhere.map { (vault, owner) -> Choice(vault.vaultId, vault.name, owner, vault.shortForm) { Sign(vaultIcon(vault.icon), size = 16.dp, tint = look.of(vault.color)) } }
	ChoiceSheet(
		stringResource(R.string.item_move_title),
		here + there,
		item.vaultId,
		onChoose = { vaultId ->
			val into = places.vaults.find { it.vaultId == vaultId }
			val other: Pair<WritableVaultProjection, String>? = elsewhere.find { it.first.vaultId == vaultId }
			if (into != null && vaultId != item.vaultId) deeds.move(account.accountId, item, into)
			else if (other != null) deeds.moveToAccount(account.accountId, item, other.first, other.second)
		},
		onLeave,
		ask = stringResource(R.string.vault_find),
		usual = places.recentVaultIds.filter { it != item.vaultId }.take(MOST_RECENT).mapNotNull { id -> here.find { it.value == id } },
		usualTitle = stringResource(R.string.ui_choice_recent),
	)
}
