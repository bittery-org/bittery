import type { AuditLogEvent } from "@bittery/client-runtime/protocol";
import { m } from "@bittery/i18n/paraglide/messages";

/** What the page knows about the ids in an event, as far as this person may see it. */
export interface KnownNames {
	/** As short as it can be without meaning somebody else too. */
	person: (userId: string) => string | undefined;
	vault: (vaultId: string) => string | undefined;
	item: (itemId: string) => { title: string; vaultId: string } | undefined;
}

/** What an event remembers besides who and when. */
interface Details {
	vaultId?: string;
	reason?: string;
	importedCount?: number;
	/** Failed tries from one address are one event. */
	tries?: number;
	role?: string;
	addedUserId?: string;
	removedUserId?: string;
	changedUserId?: string;
	newOwnerId?: string;
	/** Of somebody who is not in the Team any more, or the new one of the Team. */
	name?: string;
	/** Of an Invitation. */
	email?: string;
}

const detailsOf = ({ metadataJson }: AuditLogEvent): Details => {
	try {
		return metadataJson ? JSON.parse(metadataJson) : {};
	} catch {
		return {};
	}
};

/** An event in words. Without a name it says what kind of thing it was, never an id. */
export function eventWord(event: AuditLogEvent, known: KnownNames): string {
	const details = detailsOf(event);
	const { tries = 1 } = details;
	const id = event.entity.id ?? "";
	const vaultNamed = (vaultId = id) => {
		const name = known.vault(vaultId);
		return name ? m.event_quoted({ name }) : m.event_a_vault();
	};
	const personNamed = (userId = id) =>
		known.person(userId) ?? m.admin_somebody();
	const role = roleWord(details.role);
	const itemNamed = () => {
		const item = known.item(id);
		const vaultId = item?.vaultId ?? details.vaultId;
		if (!vaultId || !known.vault(vaultId)) return m.event_an_item();
		const vault = vaultNamed(vaultId);
		return item
			? m.event_item_in({ title: item.title, vault })
			: m.event_an_item_in({ vault });
	};
	switch (event.action) {
		case "vault_created":
			return m.event_vault_created({ vault: vaultNamed() });
		case "vault_updated": {
			const count = details.importedCount;
			if (count === undefined)
				return m.event_vault_updated({ vault: vaultNamed() });
			return count === 1
				? m.event_vault_import_one({ vault: vaultNamed() })
				: m.event_vault_import({ count, vault: vaultNamed() });
		}
		case "vault_deleted":
			return m.event_vault_deleted({ vault: vaultNamed() });
		case "vault_key_rotated":
			return m.event_vault_key({ vault: vaultNamed() });
		case "vault_member_added":
			return m.event_vault_joined({
				person: personNamed(details.addedUserId),
				vault: vaultNamed(),
			});
		case "vault_member_removed":
			return m.event_vault_left({
				person: personNamed(details.removedUserId),
				vault: vaultNamed(),
			});
		case "vault_member_role_changed":
			return m.event_vault_role({
				person: personNamed(details.changedUserId),
				vault: vaultNamed(),
				role,
			});
		case "vault_ownership_transferred":
			return m.event_vault_owner({
				person: personNamed(details.newOwnerId),
				vault: vaultNamed(),
			});
		case "vault_former_member_hidden":
			return m.event_vault_hidden({ vault: vaultNamed() });
		case "item_created":
			return m.event_item_created({ item: itemNamed() });
		case "item_updated":
			return m.event_item_updated({ item: itemNamed() });
		case "item_file_added":
			return m.event_file_added({ item: itemNamed() });
		case "item_file_renamed":
			return m.event_file_renamed({ item: itemNamed() });
		case "item_file_deleted":
			return m.event_file_deleted({ item: itemNamed() });
		case "item_deleted":
			return m.event_item_deleted({ item: itemNamed() });
		case "item_permanently_deleted":
			return m.event_item_gone({ item: itemNamed() });
		case "item_restored":
			return m.event_item_restored({ item: itemNamed() });
		case "item_moved":
			return m.event_item_moved({ item: itemNamed() });
		case "share_created":
			return m.event_link_created();
		case "share_revoked":
			return m.event_link_revoked();
		case "share_access_success":
			return m.event_link_opened();
		case "share_access_failed":
			return m.event_link_refused();
		case "share_links_closed":
			return m.event_links_closed();
		case "share_links_opened":
			return m.event_links_opened();
		case "team_member_joined":
			return m.event_team_joined();
		case "team_member_removed":
			return details.reason === "voluntary_leave"
				? m.event_team_gone()
				: m.event_team_left({ person: details.name ?? personNamed() });
		case "team_renamed":
			return m.event_team_renamed({ name: details.name ?? "" });
		case "team_picture_changed":
			return m.event_team_picture();
		case "team_invitation_sent":
			return m.event_invited({ email: details.email ?? m.admin_somebody() });
		case "team_invitation_resent":
			return m.event_invited_again({
				email: details.email ?? m.admin_somebody(),
			});
		case "team_invitation_cancelled":
			return m.event_invitation_gone({
				email: details.email ?? m.admin_somebody(),
			});
		case "team_account_locked":
			return m.event_account_locked({ person: details.name ?? personNamed() });
		case "team_account_unlocked":
			return m.event_account_unlocked({
				person: details.name ?? personNamed(),
			});
		case "team_member_role_changed":
			return m.event_team_role({ person: personNamed(), role });
		case "sign_in":
			return m.event_signed_in();
		case "sign_in_failed":
			return tries === 1
				? m.event_sign_in_failed()
				: m.event_sign_ins_failed({ count: tries });
		case "recovery_code_accepted":
			return m.event_recovery_begun();
		case "recovery_code_failed":
			return tries === 1
				? m.event_recovery_failed()
				: m.event_recoveries_failed({ count: tries });
		case "password_changed":
			return m.event_password_changed();
		case "password_reset_via_recovery":
			return m.event_password_recovered();
		case "recovery_key_setup":
		case "recovery_key_regenerated":
			return m.event_recovery_key();
		case "secret_key_regenerated":
			return m.event_secret_key();
		case "email_changed":
			return m.event_email_changed();
		case "device_revoked":
		case "session_revoked":
			return m.event_device_out();
		case "logout_all":
			return m.event_all_out();
		case "recovery_verification_locked":
			return m.event_recovery_locked();
		case "account_deleted":
			return m.event_account_deleted();
		default:
			return event.action.endsWith("_rejected")
				? m.event_refused()
				: m.event_other();
	}
}

function roleWord(role: string | undefined): string {
	switch (role) {
		case "owner":
			return m.vaults_common_role_owner();
		case "admin":
			return m.vaults_common_role_admin();
		case "read-only":
			return m.vaults_common_role_read_only();
		default:
			return m.vaults_common_role_member();
	}
}
