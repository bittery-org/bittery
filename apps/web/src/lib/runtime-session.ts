import { settledRuntimeSession } from "@bittery/client-runtime/presentation";
import { runtimeClient, startRuntime } from "./runtime";

/**
 * Whether this tab holds an unlocked Account. `/login` is the answer to everything else: it asks for
 * the master password of a locked Account and for everything when there is none.
 */
export async function isUnlocked(): Promise<boolean> {
	startRuntime();
	const session = await settledRuntimeSession(runtimeClient.session());
	return session.state === "unlocked";
}
