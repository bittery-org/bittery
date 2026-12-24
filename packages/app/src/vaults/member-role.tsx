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
import {
	Button,
	Menu,
	MenuChoice,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	Question,
	toast,
} from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";
import type { ReactNode } from "react";
import { WhatLeavingMeans } from "../team/what-leaving-means";
import { firstNameOf } from "./people";
import { VAULT_MEMBER_KEYS } from "./use-vault-members";

export type VaultMember = RuntimeVaultOption["members"][number];

export const vaultRoleName = {
	owner: (m) => m.vaults_common_role_owner(),
	admin: (m) => m.vaults_common_role_admin(),
	member: (m) => m.vaults_common_role_member(),
	"read-only": (m) => m.vaults_common_role_read_only(),
} satisfies Record<
	VaultMember["role"],
	(m: ReturnType<typeof useI18n>["m"]) => string
>;

const ROLES = ["admin", "member", "read-only"] as const;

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
	const updateRole = useRuntimeUpdateVaultMemberRole(VAULT_MEMBER_KEYS);
	const role = vaultRoleName[member.role](m);
	const canChange =
		!member.isYou &&
		member.role !== "owner" &&
		(vault.role === "owner" ||
			(vault.role === "admin" && member.role !== "admin"));
	if (!canChange)
		return <span className="text-ink-quiet text-small">{role}</span>;
	const name = firstNameOf(member.name);
	return (
		<Menu>
			<MenuTrigger
				render={
					<Button
						variant="quiet"
						className="-mr-3"
						busy={updateRole.isPending && m.members_role_changing()}
						aria-label={m.members_role_of({ name, role })}
						data-testid="member-role"
					/>
				}
			>
				{role}
				<IconChevronDown className="size-3.5" />
			</MenuTrigger>
			<MenuContent>
				<MenuChoice
					value={member.role}
					onChange={(next) =>
						updateRole.mutate(
							{ vaultId: vault.id, userId: member.userId, role: next },
							{ onError: (error) => toast.error(errorText(error)) },
						)
					}
					options={ROLES.map((value) => ({
						value,
						label: vaultRoleName[value](m),
					}))}
				/>
				<MenuSeparator />
				<MenuItem isDangerous onClick={onRemove} data-testid="member-remove">
					{m.members_remove_from({ vault: vault.name })}
				</MenuItem>
			</MenuContent>
		</Menu>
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
	const name = firstNameOf(member.name);
	const removal = useRuntimeRemoveVaultMember(VAULT_MEMBER_KEYS);
	const remove = async () => {
		try {
			const { vaultIdsDue, vaultsDueForOthers } = await removal.mutateAsync({
				vaultId: vault.id,
				userId: member.userId,
			});
			onChange(false);
			toast(m.members_removed({ name, vault: vault.name }), {
				description:
					vaultIdsDue.length + vaultsDueForOthers > 0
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
