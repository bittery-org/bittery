package com.bittery.mobile.ui.vaults

import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Trouble
import com.bittery.mobile.ui.components.VaultTile
import com.bittery.mobile.ui.components.vaultPicture
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

private enum class Asking { Share, Unshare, Delete }

/** Which Vault this is, who sees it, and what can be done with it. */
@Composable
fun VaultHead(
	vault: VaultProjection,
	/** This phone cannot open anything in it. */
	isClosed: Boolean,
	accountId: String,
	/** Who is looking. */
	me: String,
	deeds: VaultDeeds,
	onEdit: () -> Unit,
	onMembers: () -> Unit,
	/** After it is gone. */
	onLeave: () -> Unit,
) {
	var asking by remember { mutableStateOf<Asking?>(null) }
	val showMembers by rememberUpdatedState { onMembers() }
	Column(Modifier.padding(top = 14.dp, bottom = 6.dp), Arrangement.spacedBy(12.dp)) {
		Row(Modifier.fillMaxWidth().padding(start = Sizes.spacingInset), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
			VaultTile(vault.icon, vault.color, vaultPicture(vault.imageUrl))
			// The list begins right below, so the name belongs to what a finger can hit. TalkBack reads both on their own.
			Column(Modifier.weight(1f).pointerInput(Unit) { detectTapGestures { showMembers() } }) {
				val quiet = SpanStyle(look.inkQuiet, Type.small.fontSize, FontWeight.Medium, letterSpacing = Sizes.trackingCaps)
				Text(
					buildAnnotatedString {
						append(vault.name)
						vault.shortForm?.let { withStyle(quiet) { append("  $it") } }
					},
					Modifier.semantics { heading() },
					overflow = TextOverflow.Ellipsis,
					maxLines = 2,
					style = Type.title,
				)
				if (vault.isWaiting)
					Row(Modifier.heightIn(min = 28.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
						Sign(R.drawable.lucide_clock, size = 14.dp, tint = look.inkQuiet)
						Text(stringResource(R.string.vaults_detail_items_status_pending), color = look.inkQuiet, style = Type.small)
					}
				else Row(
					Modifier.clip(Shapes.inner).clickable(role = Role.Button, onClick = showMembers).heightIn(min = 28.dp),
					Arrangement.spacedBy(2.dp),
					Alignment.CenterVertically,
				) {
					Text(LocalResources.current.seenBy(vault), Modifier.weight(1f, fill = false), look.inkQuiet, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.small)
					Sign(R.drawable.lucide_chevron_right, size = 14.dp, tint = look.inkQuiet)
				}
			}
			MoreButton(vault, onEdit, showMembers) { asking = it }
		}
		vault.unconfirmedKeyId?.let { KeyNotice(vault, it, accountId, me, deeds) }
		if (vault.keyRotationDue && vault.isManaged) RotationNotice(vault, accountId, deeds, showMembers)
		if (isClosed)
			Trouble(R.drawable.lucide_lock, stringResource(R.string.vault_closed), stringResource(R.string.vault_closed_text)) {
				Button(stringResource(R.string.members_look), showMembers, size = ButtonSize.Big, sign = R.drawable.lucide_users)
			}
	}
	when (asking) {
		Asking.Share -> ShareQuestion(vault, accountId, deeds, onShared = showMembers) { asking = null }
		Asking.Unshare ->
			Question(
				stringResource(R.string.vault_unshare_title, vault.name),
				stringResource(R.string.vault_unshare),
				onConfirm = { deeds.convert(accountId, vault, isShared = false) { asking = null } },
				onLeave = { asking = null },
				cancel = stringResource(R.string.cancel),
				text = stringResource(R.string.vault_unshare_text),
				busy = if (deeds.isBusy(vault.vaultId)) stringResource(R.string.form_saving) else null,
			)
		Asking.Delete -> DeleteQuestion(vault, accountId, deeds, onDeleted = onLeave) { asking = null }
		null -> Unit
	}
}

/** Nobody is asked before Core has counted what goes. */
@Composable
private fun DeleteQuestion(vault: VaultProjection, accountId: String, deeds: VaultDeeds, onDeleted: () -> Unit, onLeave: () -> Unit) {
	var goes by remember { mutableStateOf<VaultDeeds.Goes?>(null) }
	var times by remember { mutableIntStateOf(0) }
	LaunchedEffect(vault.vaultId, times) {
		goes = deeds.whatGoesWith(accountId, vault)
		if (goes == null) onLeave()
	}
	val shown = goes ?: return
	Question(
		stringResource(R.string.vault_delete_title, vault.name),
		stringResource(R.string.vault_delete),
		onConfirm = {
			deeds.delete(accountId, vault, shown, onRefused = { times++ }) {
				onLeave()
				onDeleted()
			}
		},
		onLeave,
		cancel = stringResource(R.string.cancel),
		text = shown.words + " " + stringResource(R.string.cannot_be_undone),
		isDangerous = true,
		busy = if (deeds.isBusy(vault.vaultId)) stringResource(R.string.vault_deleting) else null,
	)
}

@Composable
private fun MoreButton(vault: VaultProjection, onEdit: () -> Unit, onMembers: () -> Unit, onAsk: (Asking) -> Unit) {
	var isOpen by remember { mutableStateOf(false) }
	SignButton(R.drawable.lucide_ellipsis, stringResource(R.string.vault_more), { isOpen = true }, tint = look.ink)
	if (!isOpen) return
	fun leaving(action: () -> Unit) = {
		isOpen = false
		action()
	}
	BottomSheet({ isOpen = false }) {
		Text(vault.name, Modifier.padding(start = 10.dp, bottom = 8.dp).semantics { heading() }, style = Type.lead)
		if (vault.isManaged) SheetEntry(R.drawable.lucide_pencil, R.string.item_edit, leaving(onEdit))
		SheetEntry(R.drawable.lucide_users, R.string.members, leaving(onMembers))
		if (vault.isOwned && !vault.isShared) SheetEntry(R.drawable.lucide_user_plus, R.string.vault_share, leaving { onAsk(Asking.Share) })
		if (vault.isOwned && vault.isShared && vault.peopleCount == 1) SheetEntry(R.drawable.lucide_lock, R.string.vault_unshare, leaving { onAsk(Asking.Unshare) })
		if (vault.isOwned) SheetEntry(R.drawable.lucide_trash_2, R.string.vault_delete, leaving { onAsk(Asking.Delete) }, look.dangerInk)
	}
}

/** Whoever opens a Vault for others wants to choose them next, and [onShared] leads there. */
@Composable
fun ShareQuestion(vault: VaultProjection, accountId: String, deeds: VaultDeeds, onShared: () -> Unit = {}, onLeave: () -> Unit) =
	Question(
		stringResource(R.string.vault_share_title, vault.name),
		stringResource(R.string.vault_share),
		onConfirm = {
			deeds.convert(accountId, vault, isShared = true) {
				onLeave()
				onShared()
			}
		},
		onLeave,
		cancel = stringResource(R.string.cancel),
		text = stringResource(R.string.vault_share_text),
		busy = if (deeds.isBusy(vault.vaultId)) stringResource(R.string.form_saving) else null,
	)

/** Somebody lost access, and the Vault needs a new key. */
@Composable
private fun RotationNotice(vault: VaultProjection, accountId: String, deeds: VaultDeeds, onLook: () -> Unit) {
	val strangers = deeds.memoryOf(accountId).strangersIn(vault)
	if (strangers.isNotEmpty())
		return Notice(
			R.drawable.lucide_user_plus,
			stringResource(R.string.members_strangers, LocalResources.current.peopleWord(strangers.map { it.name })),
			stringResource(R.string.members_strangers_first),
		) {
			Button(stringResource(R.string.members_look), onLook, kind = ButtonKind.Main, size = ButtonSize.Wide)
		}
	Notice(R.drawable.lucide_key, stringResource(R.string.vault_key_notice_title), stringResource(R.string.vault_key_notice_description)) {
		Button(
			stringResource(R.string.vault_key_notice_action_replace),
			{ deeds.replaceKey(accountId, vault, onLook = onLook) },
			kind = ButtonKind.Main,
			size = ButtonSize.Wide,
			busy = if (deeds.isBusy(vault.vaultId)) stringResource(R.string.vault_key_notice_action_replacing) else null,
		)
	}
}

/** Some Items would be lost with the new key. The page that asked for it may be gone by now. */
@Composable
fun UnreadableQuestion(unreadable: Unreadable) =
	Question(
		stringResource(R.string.vault_key_unreadable_title),
		stringResource(R.string.vault_key_unreadable_action_confirm),
		onConfirm = { unreadable.answer(true) },
		onLeave = { unreadable.answer(false) },
		cancel = stringResource(R.string.vault_key_unreadable_action_cancel),
		text =
			if (unreadable.count == 1) stringResource(R.string.vault_key_unreadable_description_single)
			else stringResource(R.string.vault_key_unreadable_description_plural, unreadable.count),
		isDangerous = true,
	)
