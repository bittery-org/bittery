import { ApiError, isApiTransportError } from "@bittery/api-contract";
import { m } from "@bittery/i18n/paraglide/messages";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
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
	AUTHENTICATION_REQUIRED: m.error_unlock_again,
	AUTHENTICATION_UNAVAILABLE: m.error_unexpected,
	CREDENTIALS_REJECTED: m.error_master_password_wrong,
	MASTER_PASSWORD_UNCHANGED: m.error_master_password_unchanged,
	ACCOUNT_LOCKED: m.error_account_locked,
	ACCOUNT_DELETED: m.error_account_deleted,
	NOT_APPLIED: m.error_not_applied,
	OUTCOME_UNKNOWN: m.error_outcome_unknown,
	CREDENTIAL_UNAVAILABLE: m.error_secret_key_needed,
	STORAGE_UNAVAILABLE: m.error_storage,
	RETRYABLE_TRANSPORT: m.error_server_problem,
	RATE_LIMITED: m.error_too_often,
	CONNECTION_REQUIRED: m.error_no_answer,
	VERSION_EVIDENCE_UNAVAILABLE: m.error_vault_updating,
	AUTHORITY_MISSING: m.error_gone,
	ACCESS_DENIED: m.error_not_allowed,
	SERVER_CLOSED: m.error_server_closed,
	SERVER_KEY_MISMATCH: m.error_server_key_mismatch,
	SERVER_NAME_UNKNOWN: m.error_server_name_unknown,
	READ_ONLY: m.error_read_only,
	VAULT_KEY_SUPERSEDED: m.error_vault_key_replaced,
	VAULT_KEY_UNCONFIRMED: m.error_vault_key_unconfirmed,
	VAULT_MEMBERS_CHANGED: m.error_vault_members_changed,
	VAULT_HAS_CHANGED: m.error_vault_has_changed,
	VAULT_NOT_CREATED: m.error_vault_not_created,
	TRAVEL_MODE_ON: m.error_travel_mode_on,
	FILE_TOO_LARGE: m.error_file_too_large,
	FILE_LIMIT_REACHED: m.error_file_limit,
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
	const code = errorCode(error);
	const againIn = code === "RATE_LIMITED" ? secondsToWait(error) : null;
	if (againIn !== null)
		return m.error_too_often_until({ time: timeIn(againIn) });
	const limit =
		code === "FILE_LIMIT_REACHED" && error instanceof RuntimeRequestError
			? error.teamPageProblem?.limitMegabytes
			: null;
	if (limit) return m.error_file_limit_of({ size: sizeOf(limit) });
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

/** What the Server says about a limit. For some nobody knows a time. */
function secondsToWait(error: unknown): number | null {
	if (error instanceof ApiError) return error.retryAfterSeconds;
	return error instanceof RuntimeRequestError
		? (error.teamPageProblem?.retryAfterSeconds ?? null)
		: null;
}

/** Whoever runs the Server says it in megabytes, and "5 GB" is easier to read than "5,120 MB". */
function sizeOf(megabytes: number): string {
	const [size, unit] =
		megabytes < 1024 ? [megabytes, "MB"] : [megabytes / 1024, "GB"];
	const number = new Intl.NumberFormat(getLocale(), {
		maximumFractionDigits: 1,
	});
	return `${number.format(size)} ${unit}`;
}

/** The next full minute after so many seconds, with the day if that is not today. */
function timeIn(seconds: number): string {
	const time = new Date(Date.now() + seconds * 1000 + 59_999);
	const isToday = time.toDateString() === new Date().toDateString();
	return new Intl.DateTimeFormat(getLocale(), {
		hour: "2-digit",
		minute: "2-digit",
		...(!isToday && { weekday: "long" }),
	}).format(time);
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
	if (status === 429) return "RATE_LIMITED";
	if (status >= 500) return "RETRYABLE_TRANSPORT";
	return "AUTHENTICATION_UNAVAILABLE";
}
