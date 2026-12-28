import { m } from "@bittery/i18n/paraglide/messages";
import type { UnsavedChange } from "../../generated/runtime-protocol/contract";

type Kind = UnsavedChange["kind"];

const KINDS: Record<Kind, () => string> = {
	createVault: m.unsaved_kind_create_vault,
	updateVault: m.unsaved_kind_update_vault,
	deleteVault: m.unsaved_kind_delete_vault,
	createItem: m.unsaved_kind_create_item,
	updateItem: m.unsaved_kind_update_item,
	setItemFavorite: m.unsaved_kind_favorite,
	trashItem: m.unsaved_kind_trash,
	restoreItem: m.unsaved_kind_restore,
	moveItem: m.unsaved_kind_move,
	permanentlyDeleteItem: m.unsaved_kind_delete_item,
	importItems: m.unsaved_kind_import,
};

const REASONS: Partial<Record<string, () => string>> = {
	item_version_conflict: m.unsaved_reason_changed,
	source_vault_mismatch: m.unsaved_reason_changed,
	attachment_state_conflict: m.unsaved_reason_changed,
	item_not_trashed: m.unsaved_reason_changed,
	item_trashed: m.unsaved_reason_trashed,
	item_not_found: m.unsaved_reason_gone,
	server_is_older: m.unsaved_reason_server_older,
	vault_key_unconfirmed: m.unsaved_reason_key_unconfirmed,
	vault_access_denied: m.unsaved_reason_no_access,
	target_vault_access_denied: m.unsaved_reason_no_access,
	team_membership_required: m.unsaved_reason_no_access,
	vault_read_only: m.unsaved_reason_read_only,
	target_vault_read_only: m.unsaved_reason_read_only,
	vault_has_changed: m.unsaved_reason_vault_has_changed,
	vault_not_created: m.unsaved_reason_vault_not_created,
	limit_reached: m.unsaved_reason_limit,
};

/** What the person did, in a few words. */
export function unsavedChangeText(kind: Kind): string {
	return KINDS[kind]();
}

/** Why the Server refused it, in one sentence. Never a code or a message of the Server. */
export function unsavedReason(rejectionCode: string, kind?: Kind): string {
	const reason = REASONS[rejectionCode] ?? m.unsaved_reason_refused;
	// Whoever may not rename or delete a Vault can often still open it.
	const isAboutVault = kind === "updateVault" || kind === "deleteVault";
	return isAboutVault && reason === m.unsaved_reason_no_access
		? m.unsaved_reason_not_manager()
		: reason();
}
