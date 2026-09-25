import { describe, expect, test } from "bun:test";
import { RuntimeRequestError } from "../client";
import {
	deriveServerReadState,
	serverReadKey,
	serverReadQuery,
} from "./server-read";

const offline = new RuntimeRequestError("CONNECTION_REQUIRED", "unreachable");
const failed = new RuntimeRequestError("RETRYABLE_TRANSPORT", "server error");

describe("deriveServerReadState", () => {
	test("a locked or absent Account serves nothing", () => {
		expect(
			deriveServerReadState({ accountId: null, data: 1, error: null }),
		).toEqual({ status: "locked" });
	});

	test("an unreachable Server is offline, not failed", () => {
		expect(
			deriveServerReadState({
				accountId: "a",
				data: undefined,
				error: offline,
			}),
		).toEqual({ status: "offline" });
		expect(
			deriveServerReadState({ accountId: "a", data: undefined, error: failed }),
		).toEqual({ status: "failed", error: failed });
	});

	test("earlier data is not served once the latest attempt failed", () => {
		expect(
			deriveServerReadState({ accountId: "a", data: 1, error: offline }),
		).toEqual({ status: "offline" });
	});

	test("loading until the first answer, then ready", () => {
		expect(
			deriveServerReadState({ accountId: "a", data: undefined, error: null }),
		).toEqual({ status: "loading" });
		expect(
			deriveServerReadState({ accountId: "a", data: 0, error: null }),
		).toEqual({ status: "ready", data: 0 });
	});
});

test("a Server read never pauses on the browser's online flag", () => {
	const query = serverReadQuery("currentUser", {} as never, "a", async () => 1);
	expect(query.networkMode).toBe("always");
	expect(query.queryKey).toEqual(serverReadKey("currentUser", "a"));
	expect(query.retry(0, offline)).toBe(false);
	expect(query.retry(0, failed)).toBe(true);
	expect(query.retry(1, failed)).toBe(false);
});

test("a resource key prefixes every Account's key", () => {
	expect([...serverReadKey("billingStatus", "a").slice(0, 2)]).toEqual([
		...serverReadKey("billingStatus"),
	]);
});
