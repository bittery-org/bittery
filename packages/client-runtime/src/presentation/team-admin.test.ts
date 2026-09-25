import { describe, expect, test } from "bun:test";
import type { RuntimeClient } from "../client";
import { serverReadKey, serverReadQuery } from "./server-read";
import {
	AUDIT_LOG_MAX_EVENTS,
	AUDIT_LOG_MAX_SEARCH_BYTES,
	canLoadMoreAuditEvents,
	deriveAuditLogQuery,
	readAuditLog,
	readTeamAdmin,
	readTeamMemberAccess,
	TEAM_ADMIN_SERVER_READS,
	teamAdminServerReadKeys,
} from "./team-admin";

const filters = {
	actionGroup: "all",
	result: "all",
	actorUserId: "all",
	search: "",
	from: null,
	to: null,
} as const;

describe("deriveAuditLogQuery", () => {
	test("the console defaults send no optional filter", () => {
		expect(deriveAuditLogQuery(filters, 50)).toEqual({
			actionGroup: "all",
			result: "all",
			actorUserId: null,
			search: null,
			from: null,
			to: null,
			limit: 50,
		});
	});

	test("chosen filters become typed fields, search trimmed", () => {
		expect(
			deriveAuditLogQuery(
				{
					actionGroup: "vault",
					result: "failure",
					actorUserId: "member-2",
					search: "  item-7 ",
					from: "2026-01-01T00:00:00.000Z",
					to: "",
				},
				100,
			),
		).toEqual({
			actionGroup: "vault",
			result: "failure",
			actorUserId: "member-2",
			search: "item-7",
			from: "2026-01-01T00:00:00.000Z",
			to: null,
			limit: 100,
		});
	});

	test("an inverted or unreadable range is no range, so the read is never refused", () => {
		const range = (from: string | null, to: string | null) => {
			const query = deriveAuditLogQuery({ ...filters, from, to }, 50);
			return { from: query.from, to: query.to };
		};
		expect(
			range("2026-02-01T00:00:00.000Z", "2026-01-01T00:00:00.000Z"),
		).toEqual({ from: null, to: null });
		expect(range("not a date", "2026-01-01T00:00:00.000Z")).toEqual({
			from: null,
			to: "2026-01-01T00:00:00.000Z",
		});
		expect(
			range("2026-01-01T00:00:00.000Z", "2026-01-01T00:00:00.000Z"),
		).toEqual({
			from: "2026-01-01T00:00:00.000Z",
			to: "2026-01-01T00:00:00.000Z",
		});
	});

	test("search text is always one Core accepts", () => {
		const search = (value: string) =>
			deriveAuditLogQuery({ ...filters, search: value }, 50).search;
		expect(search("\t item\u0000id \n")).toBe("item id");
		expect(search("é".repeat(150))).toBe("é".repeat(100));
		expect(
			new TextEncoder().encode(search("a".repeat(500)) ?? ""),
		).toHaveLength(AUDIT_LOG_MAX_SEARCH_BYTES);
		expect(search(" \u0007 ")).toBeNull();
	});

	test("the requested count stays within what Core accepts", () => {
		expect(deriveAuditLogQuery(filters, 0).limit).toBe(1);
		expect(deriveAuditLogQuery(filters, 10_000).limit).toBe(
			AUDIT_LOG_MAX_EVENTS,
		);
		expect(deriveAuditLogQuery(filters, Number.NaN).limit).toBe(1);
	});
});

test("load more is offered only while more events exist below Core's bound", () => {
	const more = { events: [], hasMore: true };
	expect(canLoadMoreAuditEvents(undefined, 50)).toBe(false);
	expect(canLoadMoreAuditEvents({ events: [], hasMore: false }, 50)).toBe(
		false,
	);
	expect(canLoadMoreAuditEvents(more, 50)).toBe(true);
	expect(canLoadMoreAuditEvents(more, AUDIT_LOG_MAX_EVENTS)).toBe(false);
});

test("each read sends one closed Runtime request", async () => {
	const calls: unknown[] = [];
	const runtime = {
		readTeamAdmin: async (input: unknown) => {
			calls.push(input);
			return { team: null, members: [] };
		},
		readTeamMemberAccess: async (input: unknown) => {
			calls.push(input);
			return {
				userId: "member-2",
				vaults: [],
				devices: [],
				shareLinks: [],
				shareLinkTotal: 0,
				activeShareLinkCount: 0,
			};
		},
		readAuditLog: async (input: unknown) => {
			calls.push(input);
			return { events: [], hasMore: false };
		},
	} as unknown as RuntimeClient;
	const signal = new AbortController().signal;
	await readTeamAdmin(runtime, "account-1", signal);
	const access = await readTeamMemberAccess("member-2")(
		runtime,
		"account-1",
		signal,
	);
	expect(access.userId).toBe("member-2");
	const query = deriveAuditLogQuery(filters, 50);
	await readAuditLog(query)(runtime, "account-1", signal);
	expect(calls).toEqual([
		{ accountId: "account-1" },
		{ accountId: "account-1", userId: "member-2" },
		{ accountId: "account-1", query },
	]);
});

test("parameterised reads key on their variables under the resource prefix", () => {
	const query = deriveAuditLogQuery(filters, 50);
	const read = serverReadQuery(
		TEAM_ADMIN_SERVER_READS.auditLog,
		{} as RuntimeClient,
		"account-1",
		readAuditLog(query),
		query,
	);
	expect(read.queryKey).toEqual([
		"runtime-server-read",
		"auditLog",
		"account-1",
		query,
	]);
	expect(teamAdminServerReadKeys()).toEqual([
		serverReadKey("teamAdmin"),
		serverReadKey("teamMemberAccess"),
		serverReadKey("auditLog"),
	]);
	for (const prefix of teamAdminServerReadKeys())
		expect(prefix).toHaveLength(2);
});
