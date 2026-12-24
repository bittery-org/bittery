import { expect, test } from "bun:test";
import {
	LOADING_SESSION,
	RuntimeRequestError,
	type RuntimeTeardown,
} from "@bittery/client-runtime/client";
import type { AccountStatus } from "@bittery/client-runtime/protocol";
import { removeAccountFromDevice } from "./account-removal";

/** A Runtime that needs these attempts until nothing of the Account is left. */
function device(...attempts: (RuntimeTeardown["failures"] | "refused")[]) {
	const calls: string[] = [];
	const others: Record<string, AccountStatus["access"]> = {};
	return {
		others,
		calls,
		client: {
			removeAccount: async (accountId: string): Promise<RuntimeTeardown> => {
				calls.push(`remove ${accountId}`);
				const failures = attempts.shift() ?? [];
				if (failures === "refused")
					throw new RuntimeRequestError("ACCOUNT_MISSING", "refused");
				return {
					scope: { type: "account", accountId },
					status: failures.length === 0 ? "complete" : "incomplete",
					failures,
				};
			},
			session: () => ({
				subscribe: () => () => {},
				getSnapshot: () => ({
					...LOADING_SESSION,
					accounts: Object.entries({ "account-1": "unlocked", ...others }).map(
						([accountId, access]) =>
							({ accountId, access, replicaRevision: "1" }) as AccountStatus,
					),
				}),
			}),
			selectAccount: (accountId: string | null) => {
				calls.push(`select ${accountId}`);
			},
		},
	};
}

test("the browser points at no Account once nothing of it is left", async () => {
	const { client, calls } = device();
	expect(await removeAccountFromDevice(client, "account-1")).toBeNull();
	expect(calls).toEqual(["remove account-1", "select null"]);
});

test("what is left is named, and the Account stays selected for the next attempt", async () => {
	const { client, calls } = device(["replica", "platformStorage"], "refused");
	expect(await removeAccountFromDevice(client, "account-1")).toEqual({
		accountId: "account-1",
		areas: ["replica", "platformStorage"],
	});
	expect(await removeAccountFromDevice(client, "account-1")).toEqual({
		accountId: "account-1",
		areas: [],
	});
	expect(calls).toEqual(["remove account-1", "remove account-1"]);

	expect(await removeAccountFromDevice(client, "account-1")).toBeNull();
	expect(calls.at(-1)).toBe("select null");
});

test("whoever else is here comes next, and first of all somebody who is open", async () => {
	const { client, calls, others } = device();
	others["account-2"] = "locked";
	others["account-3"] = "unlocked";
	await removeAccountFromDevice(client, "account-1");
	expect(calls.at(-1)).toBe("select account-3");
});
