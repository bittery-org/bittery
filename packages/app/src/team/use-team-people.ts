import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useItems } from "../items/items-provider";

export interface TeamPerson {
	userId: string;
	name: string;
	email: string;
}

const NOBODY: readonly TeamPerson[] = [];

/** Everybody else in the Team. Only the Server knows them, so without a connection there is nobody. */
export function useTeamPeople(): readonly TeamPerson[] {
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const me = useRuntimeAccountIdentity();
	const { data } = useQuery({
		queryKey: [...apiQueryKeys.teams.current, "runtime", accountId],
		queryFn: ({ signal }) => {
			if (!accountId) throw new Error("No unlocked Account");
			return runtime.readTeamPage({ accountId }, { signal });
		},
		enabled: accountId !== null,
		// A Vault can be made without them, so this is no error to talk about.
		meta: { showsOwnError: true },
	});
	return data?.members.filter(({ email }) => email !== me?.email) ?? NOBODY;
}
