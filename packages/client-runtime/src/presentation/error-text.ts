import { ApiError, isApiTransportError } from "@bittery/api-contract";
import { m } from "@bittery/i18n/paraglide/messages";
import type { RuntimeErrorCode } from "../../generated/runtime-protocol/contract";
import { RuntimeRequestError, transportErrorCode } from "../client/transport";

/**
 * What a person reads for each code. A new code without a text fails the type check.
 *
 * A lost answer looks like a failure although the Server may have applied the change. So these
 * texts name what is wrong now and what to do next, and only `NOT_APPLIED` says that nothing was done.
 */
const TEXTS: Record<RuntimeErrorCode, () => string> = {
	RECIPIENT_KEY_CHANGED: m.error_recipient_key_changed,
	RUNTIME_CLOSED: m.error_stopped,
	CANCELLED: m.error_interrupted,
	ACCOUNT_MISSING: m.error_account_unavailable,
	ACCOUNT_ALREADY_INSTALLED: m.error_account_already_here,
	AUTHENTICATION_REQUIRED: m.error_unlock_again,
	AUTHENTICATION_UNAVAILABLE: m.error_unexpected,
	CREDENTIALS_REJECTED: m.error_master_password_wrong,
	ACCOUNT_DELETED: m.error_account_deleted,
	NOT_APPLIED: m.error_not_applied,
	OUTCOME_UNKNOWN: m.error_outcome_unknown,
	CREDENTIAL_UNAVAILABLE: m.error_secret_key_needed,
	STORAGE_UNAVAILABLE: m.error_storage,
	RETRYABLE_TRANSPORT: m.error_server_problem,
	CONNECTION_REQUIRED: m.error_no_answer,
	VERSION_EVIDENCE_UNAVAILABLE: m.error_vault_updating,
	AUTHORITY_MISSING: m.error_gone,
	ACCESS_DENIED: m.error_not_allowed,
	READ_ONLY: m.error_read_only,
	VAULT_KEY_SUPERSEDED: m.error_vault_key_replaced,
	VAULT_KEY_UNCONFIRMED: m.error_vault_key_unconfirmed,
	VAULT_MEMBERS_CHANGED: m.error_vault_members_changed,
	QUOTA_EXCEEDED: m.error_limit_reached,
	SIZE_REJECTED: m.error_too_large,
	SOURCE_FAILURE: m.error_file_unreadable,
	SINK_FAILURE: m.error_file_not_saved,
	INVARIANT_VIOLATION: m.error_unexpected,
};

/**
 * The text for any error a person can see. It never contains a message of the Server or of Core.
 *
 * Core uses `AUTHENTICATION_UNAVAILABLE` whenever the Server refuses something without a reason
 * that has its own code. A screen that knows what the reason can be there passes it as `refused`.
 */
export function errorText(error: unknown, refused?: string): string {
	if (serverStatus(error) === 429) return m.error_too_often();
	const code = errorCode(error);
	return code === "AUTHENTICATION_UNAVAILABLE" && refused !== undefined
		? refused
		: TEXTS[code]();
}

/** Why one of several things did not work, for an answer that names a code for each. */
export function refusalText(code: RuntimeErrorCode): string {
	return TEXTS[code]();
}

/** The person closed a question, or left. They know that and need no message. */
export function isCancelled(error: unknown): boolean {
	return errorCode(error) === "CANCELLED";
}

function serverStatus(error: unknown): number | undefined {
	if (error instanceof ApiError) return error.status;
	return error instanceof RuntimeRequestError
		? error.teamPageProblem?.status
		: undefined;
}

function errorCode(error: unknown): RuntimeErrorCode {
	if (isApiTransportError(error)) return "CONNECTION_REQUIRED";
	if (error instanceof ApiError) return apiErrorCode(error.status);
	if ((error as { name?: unknown } | null)?.name === "AbortError")
		return "CANCELLED";
	return transportErrorCode(error);
}

/** The public pages still use the API client. Its answers mean the same as Core's. */
function apiErrorCode(status: number): RuntimeErrorCode {
	if (status === 401) return "AUTHENTICATION_REQUIRED";
	if (status === 403) return "ACCESS_DENIED";
	if (status === 404) return "AUTHORITY_MISSING";
	if (status === 413) return "SIZE_REJECTED";
	if (status >= 500) return "RETRYABLE_TRANSPORT";
	return "AUTHENTICATION_UNAVAILABLE";
}
