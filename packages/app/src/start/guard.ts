import type { RuntimeClient } from "@bittery/client-runtime/client";
import { settledRuntimeSession } from "@bittery/client-runtime/presentation";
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
