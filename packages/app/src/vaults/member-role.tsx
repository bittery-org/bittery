import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeRemoveVaultMember,
	useRuntimeUpdateVaultMemberRole,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question } from "@bittery/ui";
import type { ReactNode } from "react";
import { useToast } from "../frame/messages";
import { TEAM_KEYS } from "../team/use-team";
import { WhatLeavingMeans } from "../team/what-leaving-means";
import { firstNameOf } from "./people";
import { useStrangers } from "./remembered-here";
import { RoleMenu, vaultRoleName } from "./role-menu";

export type VaultMember = RuntimeVaultOption["members"][number];

/** What somebody may do in the Vault. Nobody changes the owner, and admins do not change each other. */
export function MemberRole({
	vault,
	member,
	onRemove,
}: {
	vault: RuntimeVaultOption;
	member: VaultMember;
	onRemove: () => void;
}): ReactNode {
	const { m } = useI18n();
	const toast = useToast();
	const updateRole = useRuntimeUpdateVaultMemberRole(TEAM_KEYS);
	const role = vaultRoleName[member.role](m);
	const canChange =
		!member.isYou &&
		member.role !== "owner" &&
		(vault.role === "owner" ||
			(vault.role === "admin" && member.role !== "admin"));
	if (!canChange)
		return <span className="text-ink-quiet text-small">{role}</span>;
	return (
		<RoleMenu
			role={member.role}
			label={m.members_role_of({ name: firstNameOf(member.name), role })}
			busy={updateRole.isPending && m.members_role_changing()}
			onChange={(next) =>
				updateRole.mutate(
					{ vaultId: vault.id, userId: member.userId, role: next },
					{ onError: (error) => toast.error(errorText(error)) },
				)
			}
			removeLabel={m.members_remove_from({ vault: vault.name })}
			onRemove={onRemove}
		/>
	);
}

export function RemoveFromVault({
	vault,
	member,
	isOpen,
	onChange,
}: {
	vault: RuntimeVaultOption;
	member: VaultMember;
	isOpen: boolean;
	onChange: (isOpen: boolean) => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const name = firstNameOf(member.name);
	const removal = useRuntimeRemoveVaultMember(TEAM_KEYS);
	const { rememberKnown } = useStrangers();
	const remove = async () => {
		try {
			const { vaultIdsDue, vaultsDueForOthers, membersChanged } =
				await removal.mutateAsync({
					vaultId: vault.id,
					userId: member.userId,
				});
			onChange(false);
			if (membersChanged) rememberKnown([vault]);
			toast(m.members_removed({ name, vault: vault.name }), {
				description: membersChanged
					? m.members_strangers_first()
					: vaultIdsDue.length + vaultsDueForOthers > 0
						? m.members_key_due()
						: undefined,
			});
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		}
	};
	return (
		<Question
			open={isOpen}
			onOpenChange={onChange}
			title={m.members_remove_title({ name, vault: vault.name })}
			cancelLabel={m.cancel()}
			confirmLabel={m.members_remove({ name })}
			isDangerous
			staysOpen
			busy={removal.isPending && m.members_removing()}
			testId="remove-member-question"
			onConfirm={() => void remove()}
		>
			<WhatLeavingMeans
				name={name}
				access={m.members_remove_at_once_text({ name })}
				vaultIds={[vault.id]}
			/>
		</Question>
	);
}
