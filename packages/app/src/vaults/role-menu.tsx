import type { VaultRole } from "@bittery/client-runtime/protocol";
import type { m as messages } from "@bittery/i18n/paraglide/messages";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Menu,
	MenuChoice,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
} from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";

export const vaultRoleName: Record<VaultRole, (m: typeof messages) => string> =
	{
		owner: (m) => m.vaults_common_role_owner(),
		admin: (m) => m.vaults_common_role_admin(),
		member: (m) => m.vaults_common_role_member(),
		"read-only": (m) => m.vaults_common_role_read_only(),
	};

/** What somebody can get. A Vault has one owner. */
export const ROLES = ["admin", "member", "read-only"] as const;

/** What somebody may do in a Vault, and the way to take it from them. */
export function RoleMenu({
	role,
	label,
	busy,
	onChange,
	removeLabel,
	onRemove,
}: {
	role: VaultRole;
	/** For a screen reader: whose role this is. */
	label: string;
	busy?: string | false;
	onChange: (role: VaultRole) => void;
	removeLabel: string;
	onRemove: () => void;
}) {
	const { m } = useI18n();
	return (
		<Menu>
			<MenuTrigger
				render={
					<Button
						variant="quiet"
						className="-mr-3"
						busy={busy}
						aria-label={label}
						data-testid="member-role"
					/>
				}
			>
				{vaultRoleName[role](m)}
				<IconChevronDown className="size-3.5" />
			</MenuTrigger>
			<MenuContent>
				<MenuChoice
					value={role}
					onChange={onChange}
					options={ROLES.map((value) => ({
						value,
						label: vaultRoleName[value](m),
					}))}
				/>
				<MenuSeparator />
				<MenuItem isDangerous onClick={onRemove} data-testid="member-remove">
					{removeLabel}
				</MenuItem>
			</MenuContent>
		</Menu>
	);
}
