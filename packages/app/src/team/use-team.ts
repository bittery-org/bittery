import type { TeamPageData } from "@bittery/client-runtime/protocol";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useItems } from "../items/items-provider";

/** Everything that says who is in the Team. A command for the Team makes all of it stale. */
export const TEAM_KEYS = [apiQueryKeys.teams.all];

/** The Team as the Server knows it. Without a connection there is none. */
export function useTeam() {
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	return useQuery({
		queryKey: [...apiQueryKeys.teams.current, "runtime", accountId],
		queryFn: ({ signal }) => {
			if (!accountId) throw new Error("No unlocked Account");
			return runtime.readTeamPage({ accountId }, { signal });
		},
		enabled: accountId !== null,
		// Others join, leave and answer Invitations, and nothing tells this page about it.
		refetchOnWindowFocus: "always",
		// Who shows the Team says so in its place. A Vault can be made without it.
		meta: { showsOwnError: true },
	});
}

export type TeamPerson = TeamPageData["members"][number];
export type OpenInvitation = TeamPageData["invitations"][number];

const NOBODY: readonly TeamPerson[] = [];

/** Everybody else in the Team. */
export function useTeamPeople(): readonly TeamPerson[] {
	const me = useRuntimeAccountIdentity();
	return (
		useTeam().data?.members.filter(({ email }) => email !== me?.email) ?? NOBODY
	);
}

/** Owners and admins invite people and remove them. */
export const canManageTeam = (team: TeamPageData["team"] | undefined) =>
	team?.userRole === "owner" || team?.userRole === "admin";
