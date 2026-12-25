package com.bittery.mobile.ui.items.unsaved

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.UnsavedChange
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.items.ItemDeeds
import com.bittery.mobile.ui.items.WaitingNotice
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.KeyTalk
import com.bittery.mobile.ui.vaults.VaultDeeds
import com.bittery.mobile.ui.vaults.isWritable

/** The Server has lost it, or only has an older version. Everything of it goes back in one step. */
val UnsavedChange.isNewerHere
	get() = rejectionCode == "server_is_older"

private val List<UnsavedChange>.itemCount
	get() = sumOf { it.items.size }

@Composable
fun counted(@StringRes one: Int, @StringRes many: Int, count: Int) = if (count == 1) stringResource(one) else stringResource(many, count)

/** Says above every list that something is not saved. [onShow] is told whether somebody has already tried to save it all. */
@Composable
fun UnsavedNotice(unsaved: List<UnsavedChange>, accountId: String, deeds: ItemDeeds, onShow: (wasLeft: Boolean) -> Unit) {
	if (unsaved.isEmpty()) return
	val (newer, others) = unsaved.partition { it.isNewerHere }
	// The answer can take a while, and then nobody may be here any more.
	var isLeft by remember { mutableStateOf(false) }
	LaunchedEffect(isLeft) {
		if (isLeft) onShow(true)
		isLeft = false
	}
	WaitingNotice({
		if (newer.isNotEmpty()) NewerText(newer.itemCount)
		if (others.isNotEmpty()) Text(counted(R.string.unsaved_notice, R.string.unsaved_notice_plural, others.size), style = Type.small)
	}) {
		// What needs an answer first is asked on the page.
		if (newer.isNotEmpty()) SaveNewerButton(newer.itemCount, accountId, deeds) { isLeft = it }
		Button(stringResource(R.string.unsaved_notice_action), { onShow(false) })
	}
}

@Composable
private fun NewerText(count: Int) {
	Text(counted(R.string.newer_title, R.string.newer_title_plural, count), style = Type.small.medium)
	Text(stringResource(R.string.newer_text), color = look.inkSoft, style = Type.small)
}

@Composable
private fun SaveNewerButton(count: Int, accountId: String, deeds: ItemDeeds, onAnswer: (isLeft: Boolean) -> Unit) =
	Button(
		stringResource(if (count == 1) R.string.newer_save else R.string.newer_save_all),
		{ deeds.saveNewer(accountId, onAnswer = onAnswer) },
		kind = ButtonKind.Main,
		busy = if (deeds.isBusy(accountId)) stringResource(R.string.form_saving) else null,
	)

/**
 * What the Server does not have any more, as a number and one button. There can be hundreds, so each one of them
 * is shown only when somebody asks.
 */
@Composable
fun NewerItems(
	changes: List<UnsavedChange>,
	places: ItemPlacesProjection,
	accountId: String,
	me: String,
	/** Somebody has pressed the button already, and some are still there. */
	wasLeft: Boolean,
	deeds: ItemDeeds,
	vaultDeeds: VaultDeeds,
	/** Whether each one of them is shown below. */
	isOpen: Boolean,
	onOpen: (Boolean) -> Unit,
) {
	var isLeft by rememberSaveable { mutableStateOf(wasLeft) }
	Column(
		Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 6.dp),
		Arrangement.spacedBy(4.dp),
	) {
		NewerText(changes.itemCount)
		SaveNewerButton(changes.itemCount, accountId, deeds) { isLeft = it }
		if (isLeft) {
			val locked = places.vaults.find { vault -> vault.unconfirmedKeyId != null && changes.any { it.vaultId == vault.vaultId } }
			if (locked != null) LeftForKey(locked, changes.filter { it.vaultId == locked.vaultId }.itemCount, accountId, me, vaultDeeds) { deeds.saveNewer(accountId) { isLeft = it } }
			else LeftForVault(changes.itemCount, places.vaults.filter(VaultProjection::isWritable), !deeds.isBusy(accountId)) { deeds.saveNewer(accountId, it) { left -> isLeft = left } }
		}
		Button(stringResource(if (isOpen) R.string.newer_hide else R.string.newer_show), { onOpen(!isOpen) })
	}
}

/** They wait for the answer to a question about their Vault. */
@Composable
private fun LeftForKey(vault: VaultProjection, count: Int, accountId: String, me: String, deeds: VaultDeeds, onConfirmed: () -> Unit) {
	var askedKey by remember { mutableStateOf<String?>(null) }
	Text(
		if (count == 1) stringResource(R.string.newer_left_key, vault.name) else stringResource(R.string.newer_left_key_plural, count, vault.name),
		Modifier.padding(top = 8.dp),
		style = Type.small,
	)
	Button(stringResource(R.string.key_notice_ask), { askedKey = vault.unconfirmedKeyId })
	askedKey?.takeIf { it == vault.unconfirmedKeyId }?.let { KeyTalk(vault, it, accountId, me, deeds, onConfirmed) { askedKey = null } }
}

/** Their own Vault is gone, so somebody has to say where they belong now. */
@Composable
private fun LeftForVault(count: Int, vaults: List<VaultProjection>, isEnabled: Boolean, onChoose: (vaultId: String) -> Unit) {
	var isChoosing by remember { mutableStateOf(false) }
	Text(counted(R.string.newer_left_vault, R.string.newer_left_vault_plural, count), Modifier.padding(top = 8.dp), style = Type.small)
	Button(stringResource(R.string.vault_choose), { isChoosing = true }, isEnabled = isEnabled && vaults.isNotEmpty())
	if (isChoosing) VaultSheet(stringResource(R.string.vault_choose), vaults, onChoose) { isChoosing = false }
}
