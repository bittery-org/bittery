import {
	type RuntimeClient,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import { gateLocalTeardown } from "./account-deletion";
import {
	getTransitionalAccountId,
	readAccountDeletionMarker,
	writeAccountDeletionMarker,
} from "./storage";

/** Signs an Account out, unless a deletion that did not finish still needs its Session. */
export async function signOutAccount(
	client: Pick<RuntimeClient, "signOut">,
	accountId: string,
): Promise<void> {
	const transitionalAccountId = await getTransitionalAccountId();
	if (
		transitionalAccountId !== null &&
		gateLocalTeardown(
			{ runtimeAccountId: accountId, transitionalAccountId },
			{
				readMarker: readAccountDeletionMarker,
				writeMarker: writeAccountDeletionMarker,
			},
		) === "recoveryRequired"
	) {
		throw new RuntimeRequestError(
			"AUTHENTICATION_UNAVAILABLE",
			"Account deletion recovery must finish before sign-out.",
		);
	}
	await client.signOut(accountId);
}
