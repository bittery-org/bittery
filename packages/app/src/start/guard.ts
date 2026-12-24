import type { RuntimeClient } from "@bittery/client-runtime/client";
import {
	currentUserQuery,
	settledRuntimeSession,
} from "@bittery/client-runtime/presentation";
import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";

type Client = Pick<RuntimeClient, "session">;

/**
 * Whether there is an unlocked Account. `/login` is the answer to everything else: it asks for the
 * master password of a locked Account and for everything when there is none.
 */
export async function isUnlocked(client: Client): Promise<boolean> {
	const session = await settledRuntimeSession(client.session());
	return session.state === "unlocked";
}

/** Guards the pages of the app. Unlocking leads back to the one somebody asked for. */
export async function requireUnlocked(
	client: Client,
	location: { href: string },
): Promise<void> {
	if (await isUnlocked(client)) return;
	throw redirect({
		to: "/login",
		// `/vaults` is where it leads anyway.
		search:
			location.href === "/vaults" ? undefined : { redirect: location.href },
	});
}

/**
 * Guards the administration. Only the Server knows the role, so without an answer nobody gets in and
 * nobody is sent away: the error reaches the page, and trying again asks again.
 */
export async function requireTeamManager(
	client: RuntimeClient,
	queryClient: QueryClient,
): Promise<void> {
	const { accountId } = client.session().getSnapshot();
	if (accountId === null) throw redirect({ to: "/vaults" });
	const { role } = await queryClient.fetchQuery(
		currentUserQuery(client, accountId),
	);
	if (role !== "owner" && role !== "admin") throw redirect({ to: "/team" });
}
