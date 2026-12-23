import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { gateRuntimeAuthentication } from "./account-deletion";
import {
	readAccountDeletionMarker,
	writeAccountDeletionMarker,
} from "./storage";

/** Every way into an Account waits until an Account deletion with an open outcome is settled. */
export function assertRuntimeAuthenticationAllowed(): void {
	if (
		gateRuntimeAuthentication({
			readMarker: readAccountDeletionMarker,
			writeMarker: writeAccountDeletionMarker,
		}) === "recoveryRequired"
	) {
		throw new RuntimeRequestError(
			"AUTHENTICATION_UNAVAILABLE",
			"Account deletion recovery must finish before authentication.",
		);
	}
}
