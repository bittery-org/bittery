import type { TeamPageData } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useItems } from "../items/items-provider";

/** Everything that says who is in the Team. A command for the Team makes all of it stale. */
export const TEAM_KEYS = [apiQueryKeys.teams.all];

/**
 * The Team as the Server knows it. Without a connection there is none. It names the Vaults that somebody
 * waits for, so it is asked again when this Device shows other ones, and nothing of it stays behind.
 * `isAskedAgain` is for whoever comes to look at the people: a hint takes what the app has.
 */
export function useTeam({ isAskedAgain = false } = {}) {
	const runtime = useRuntimeClient();
	const { accountId, sortedVaults } = useItems();
	const vaultIds = sortedVaults.map(({ id }) => id);
	const isShown = ({ vaultId }: { vaultId: string }) =>
		vaultIds.includes(vaultId);
	return useQuery({
		queryKey: [...apiQueryKeys.teams.current, "runtime", accountId, vaultIds],
		queryFn: ({ signal }) => {
			if (!accountId) throw new Error("No unlocked Account");
			return runtime.readTeamPage({ accountId }, { signal });
		},
		enabled: accountId !== null,
		placeholderData: (before, query) =>
			query?.queryKey.includes(accountId) ? before : undefined,
		// The answer of a moment ago may name a Vault that Travel mode hides now.
		select: (page): TeamPageData => ({
			...page,
			members: page.members.map((member) => ({
				...member,
				waitingVaults: member.waitingVaults.filter(isShown),
			})),
			invitations: page.invitations.map((invitation) => ({
				...invitation,
				vaults: invitation.vaults.filter(isShown),
			})),
		}),
		gcTime: 0,
		// Others join, leave and answer Invitations, and nothing tells this Device about it.
		refetchOnWindowFocus: "always",
		refetchOnMount: isAskedAgain ? "always" : true,
		// Who shows the Team says so in its place. A Vault can be made without it.
		meta: { showsOwnError: true },
	});
}

export type TeamPerson = TeamPageData["members"][number];
export type OpenInvitation = TeamPageData["invitations"][number];

const NOBODY: readonly TeamPerson[] = [];

export const byName = (a: TeamPerson, b: TeamPerson) =>
	a.name.localeCompare(b.name);

/** Everybody else in the Team, in the order in which somebody looks for them. */
export function useTeamPeople(): readonly TeamPerson[] {
	const { data } = useTeam();
	const others = data?.members.filter(({ userId }) => userId !== data.user.id);
	return others?.sort(byName) ?? NOBODY;
}

/** Owners and admins invite people and remove them. */
export const canManageTeam = (team: TeamPageData["team"] | undefined) =>
	team?.userRole === "owner" || team?.userRole === "admin";
