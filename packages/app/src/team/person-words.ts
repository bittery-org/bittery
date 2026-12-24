import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import type { m as messages } from "@bittery/i18n/paraglide/messages";
import type { TeamPerson } from "./use-team";

export const teamRoleName: Record<
	TeamPerson["role"],
	(m: typeof messages) => string
> = {
	owner: (m) => m.team_role_owner(),
	admin: (m) => m.team_role_admin(),
	member: (m) => m.team_role_member(),
};

/** The Vaults that a person has together with whoever looks at them. */
export const sharedVaults = (
	vaults: readonly RuntimeVaultOption[],
	userId: string,
) =>
	vaults.flatMap((vault) => {
		const member = vault.members.find((each) => each.userId === userId);
		return member ? [{ vault, member }] : [];
	});
