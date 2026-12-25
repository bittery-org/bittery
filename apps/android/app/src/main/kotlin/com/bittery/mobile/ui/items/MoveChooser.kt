package com.bittery.mobile.ui.items

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.WritableVaultProjection
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.settings.label
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.flow.map

/** Two open Accounts can see the same shared Vault, so only both together say where an Item goes. */
data class Destination(val accountId: String, val vaultId: String)

/** The Vaults of the other Accounts. One that this Account can write to itself is only here, because the way there would be a copy. */
fun elsewhere(accountId: String, item: ListedItem, here: List<VaultProjection>, writable: List<WritableVaultProjection>): List<WritableVaultProjection> {
	val known = here.map { it.vaultId } + item.vaultId
	return writable.filter { it.accountId != accountId && it.vaultId !in known }
}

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
	val mine = places.vaults.filter { it.isWritable }
	val others = elsewhere(account.accountId, item, mine, writable).mapNotNull { vault -> all.find { it.accountId == vault.accountId }?.let { vault to it.label(all) } }
	val here =
		mine.map { vault ->
			val note = if (vault.members.size > 1) stringResource(R.string.vault_people, vault.members.size) else stringResource(R.string.vault_you_alone)
			Choice(Destination(account.accountId, vault.vaultId), vault.name, note, vault.shortForm) { VaultSign(vault) }
		}
	val there = others.map { (vault, owner) -> Choice(Destination(vault.accountId, vault.vaultId), vault.name, owner, vault.shortForm) { VaultSign(vault.icon, vault.color, vault.imageUrl) } }
	ChoiceSheet(
		stringResource(R.string.item_move_title),
		here + there,
		Destination(account.accountId, item.vaultId),
		onChoose = { (accountId, vaultId) ->
			if (accountId == account.accountId) mine.find { it.vaultId == vaultId && vaultId != item.vaultId }?.let { deeds.move(accountId, item, it) }
			else others.find { (vault) -> vault.accountId == accountId && vault.vaultId == vaultId }?.let { (vault, owner) -> deeds.moveToAccount(account.accountId, item, vault, owner) }
		},
		onLeave,
		ask = stringResource(R.string.vault_find),
		usual = places.recentVaultIds.filter { it != item.vaultId }.take(MOST_RECENT).mapNotNull { id -> here.find { it.value.vaultId == id } },
		usualTitle = stringResource(R.string.ui_choice_recent),
	)
}
