import { expect, mock, test } from "bun:test";
import {
	LOADING_SESSION,
	type RuntimeSessionSnapshot,
} from "@bittery/client-runtime/client";

const said: string[] = [];
mock.module("@bittery/ui", () => ({
	toast: (text: string) => said.push(text),
}));
mock.module("./other-accounts", () => ({
	labelOf: ({ accountId }: { accountId: string }) => accountId,
}));
const { openOthers } = await import("./open-others");
const m = {
	accounts_still_locked: ({ names }: { names: string }) => `locked: ${names}`,
} as unknown as Parameters<typeof openOthers>[3];

type Account = RuntimeSessionSnapshot["accounts"][number];

/** A Device with one open Account and others that have their own passwords. */
function device(passwords: Record<string, string>) {
	const open = new Set(["mine"]);
	const tried: string[][] = [];
	return {
		tried,
		client: {
			session: () => ({
				subscribe: () => () => {},
				getSnapshot: () => ({
					...LOADING_SESSION,
					accounts: ["mine", ...Object.keys(passwords)].map(
						(accountId) =>
							({
								accountId,
								access: open.has(accountId) ? "unlocked" : "locked",
								replicaRevision: "1",
							}) as Account,
					),
				}),
			}),
			quickUnlockAccounts: async (input: {
				accountIds: string[];
				masterPassword: string;
			}) => {
				tried.push(input.accountIds);
				return input.accountIds.map((accountId) => {
					const isRight = passwords[accountId] === input.masterPassword;
					if (isRight) open.add(accountId);
					return {
						accountId,
						failure: isRight ? null : ("CREDENTIALS_REJECTED" as const),
					};
				});
			},
		},
	};
}

test("one password opens every Account it fits, and says which one it does not", async () => {
	const { client, tried } = device({ work: "same", club: "other" });
	await openOthers(client, "mine", "same", m);
	expect(tried).toEqual([["work", "club"]]);
	expect(said).toEqual(["locked: club"]);

	// Each wrong attempt counts at the Server of that Account.
	await openOthers(client, "mine", "same", m);
	expect(tried).toHaveLength(1);
	expect(said).toHaveLength(2);
});
