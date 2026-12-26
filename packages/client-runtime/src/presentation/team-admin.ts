import type {
	RuntimeAuditLog,
	RuntimeAuditLogQuery,
	RuntimeClient,
	RuntimeTeamAdmin,
	RuntimeTeamMemberAccess,
} from "../client";
import { serverReadKey } from "./server-read";

/**
 * The online-only Team administration reads. Each resource has one query key, shared by its
 * hook and by every invalidation after a Team command, so one refresh reaches all callers.
 */
export const TEAM_ADMIN_SERVER_READS = Object.freeze({
	team: "teamAdmin",
	memberAccess: "teamMemberAccess",
	auditLog: "auditLog",
} as const);

/** One "Load more" step, and Core's bound on a single audit read. */
export const AUDIT_LOG_PAGE_SIZE = 50;
export const AUDIT_LOG_MAX_EVENTS = 500;

export function readTeamAdmin(
	runtime: RuntimeClient,
	accountId: string,
	signal: AbortSignal,
): Promise<RuntimeTeamAdmin> {
	return runtime.readTeamAdmin({ accountId }, { signal });
}

/**
 * One member's access inventory. A User who is not on the current Team is
 * `AUTHORITY_MISSING`.
 */
export function readTeamMemberAccess(userId: string) {
	return (
		runtime: RuntimeClient,
		accountId: string,
		signal: AbortSignal,
	): Promise<RuntimeTeamMemberAccess> =>
		runtime.readTeamMemberAccess({ accountId, userId }, { signal });
}

export function readAuditLog(query: RuntimeAuditLogQuery) {
	return (
		runtime: RuntimeClient,
		accountId: string,
		signal: AbortSignal,
	): Promise<RuntimeAuditLog> =>
		runtime.readAuditLog({ accountId, query }, { signal });
}

/** Prefix keys that invalidate every Account's Team administration reads. */
export function teamAdminServerReadKeys() {
	return Object.values(TEAM_ADMIN_SERVER_READS).map((resource) =>
		serverReadKey(resource),
	);
}

/** The admin console's filter controls, in the shape its UI holds them. */
export interface AuditLogFilters {
	actionGroup: RuntimeAuditLogQuery["actionGroup"];
	result: RuntimeAuditLogQuery["result"];
	/** A member's User id, or `"all"`. */
	actorUserId: string;
	search: string;
	/** Instants the host already converted to ISO 8601, or blank for no bound. */
	from: string | null;
	to: string | null;
}

/** Core's (and the Server's) bound on audit search text, in UTF-8 bytes. */
export const AUDIT_LOG_MAX_SEARCH_BYTES = 200;

/**
 * Search text as Core accepts it: control characters become spaces, surrounding space is
 * dropped, and text past the byte bound is cut at a character boundary, so typing or pasting
 * can never turn the console into a refused read.
 */
function auditSearch(value: string): string {
	const encoder = new TextEncoder();
	const characters = Array.from(value.replace(/\p{Cc}/gu, " ").trim());
	while (
		encoder.encode(characters.join("")).length > AUDIT_LOG_MAX_SEARCH_BYTES
	)
		characters.pop();
	return characters.join("").trim();
}

/**
 * The time bounds as Core accepts them. An unreadable bound is no bound. An inverted range
 * is no range: the console shows neither date, so there is nothing a user could see to
 * correct, and swapping would silently search a window nobody chose.
 */
function auditRange(from: string | null, to: string | null) {
	const fromTime = from ? Date.parse(from) : Number.NaN;
	const toTime = to ? Date.parse(to) : Number.NaN;
	const bound = {
		from: Number.isNaN(fromTime) ? null : from,
		to: Number.isNaN(toTime) ? null : to,
	};
	if (bound.from !== null && bound.to !== null && fromTime > toTime)
		return { from: null, to: null };
	return bound;
}

/**
 * The typed query for the console's filters and requested event count. Blank search and
 * the `"all"` actor are no filter; the count is clamped to what Core accepts.
 */
export function deriveAuditLogQuery(
	filters: AuditLogFilters,
	limit: number,
): RuntimeAuditLogQuery {
	const search = auditSearch(filters.search);
	const range = auditRange(filters.from, filters.to);
	return {
		actionGroup: filters.actionGroup,
		result: filters.result,
		actorUserId: filters.actorUserId === "all" ? null : filters.actorUserId,
		search: search === "" ? null : search,
		from: range.from,
		to: range.to,
		limit: Math.min(
			AUDIT_LOG_MAX_EVENTS,
			Math.max(1, Math.trunc(Number.isFinite(limit) ? limit : 1)),
		),
	};
}

/** Whether the console may offer one more "Load more" step. */
export function canLoadMoreAuditEvents(
	log: RuntimeAuditLog | undefined,
	limit: number,
): boolean {
	return !!log?.hasMore && limit < AUDIT_LOG_MAX_EVENTS;
}
