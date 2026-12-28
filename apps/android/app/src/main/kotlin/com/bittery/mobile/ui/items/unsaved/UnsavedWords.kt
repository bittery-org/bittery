package com.bittery.mobile.ui.items.unsaved

import androidx.annotation.StringRes
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.OperationProjectionKind

/** What the person did. */
@get:StringRes
val OperationProjectionKind.label
	get() =
		when (this) {
			OperationProjectionKind.CreateVault -> R.string.unsaved_kind_create_vault
			OperationProjectionKind.UpdateVault -> R.string.unsaved_kind_update_vault
			OperationProjectionKind.DeleteVault -> R.string.unsaved_kind_delete_vault
			OperationProjectionKind.CreateItem -> R.string.unsaved_kind_create_item
			OperationProjectionKind.UpdateItem -> R.string.unsaved_kind_update_item
			OperationProjectionKind.SetItemFavorite -> R.string.unsaved_kind_favorite
			OperationProjectionKind.TrashItem -> R.string.unsaved_kind_trash
			OperationProjectionKind.RestoreItem -> R.string.unsaved_kind_restore
			OperationProjectionKind.MoveItem -> R.string.unsaved_kind_move
			OperationProjectionKind.PermanentlyDeleteItem -> R.string.unsaved_kind_delete_item
			OperationProjectionKind.ImportItems -> R.string.unsaved_kind_import
		}

/** Why the Server refused it, in one sentence. Never a code or a message of the Server. */
@StringRes
fun reasonOf(rejectionCode: String, kind: OperationProjectionKind? = null): Int {
	// Whoever may not rename or delete a Vault can often still open it.
	val isAboutVault = kind == OperationProjectionKind.UpdateVault || kind == OperationProjectionKind.DeleteVault
	return when (rejectionCode) {
		"item_version_conflict", "source_vault_mismatch", "attachment_state_conflict", "item_not_trashed" -> R.string.unsaved_reason_changed
		"item_trashed" -> R.string.unsaved_reason_trashed
		"item_not_found" -> R.string.unsaved_reason_gone
		"vault_access_denied", "target_vault_access_denied", "team_membership_required" ->
			if (isAboutVault) R.string.unsaved_reason_not_manager else R.string.unsaved_reason_no_access
		"vault_read_only", "target_vault_read_only" -> R.string.unsaved_reason_read_only
		"vault_has_changed" -> R.string.unsaved_reason_vault_has_changed
		"vault_not_created" -> R.string.unsaved_reason_vault_not_created
		"limit_reached" -> R.string.unsaved_reason_limit
		"server_is_older" -> R.string.unsaved_reason_server_older
		"vault_key_unconfirmed" -> R.string.unsaved_reason_key_unconfirmed
		else -> R.string.unsaved_reason_refused
	}
}
