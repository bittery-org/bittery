import { transportErrorCode } from "../client/transport";

/**
 * Whether the Server may have applied a signup, a recovery or a credential change that ended with this
 * error. Besides
 * Core's own answer that is every error of a call that did not come back: Core may have sent the
 * request before.
 */
export function mayHaveBeenApplied(error: unknown): boolean {
	const code = transportErrorCode(error);
	return (
		code === "OUTCOME_UNKNOWN" ||
		code === "RUNTIME_CLOSED" ||
		code === "CANCELLED" ||
		code === "INVARIANT_VIOLATION"
	);
}
