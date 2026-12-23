import { describe, expect, test } from "bun:test";
import type { RuntimeVaultKeyReplacement } from "@bittery/client-runtime/client";
import type { VerifiedRecipientGesture } from "./recipient-key-verification";
import { replaceVaultKey } from "./replace-vault-key";

const unverified = (...userIds: string[]): RuntimeVaultKeyReplacement => ({
	type: "vaultKeyNeedsVerification",
	vaultId: "vault",
	members: userIds.map((userId) => ({ userId, publicKey: `key-${userId}` })),
});

function setup(
	answers: RuntimeVaultKeyReplacement[],
	refuse = false,
	leaveUnreadable = async (_count: number) => false,
) {
	const prompts: string[] = [];
	const accepted: number[] = [];
	const gesture: VerifiedRecipientGesture = {
		accountId: "account",
		signal: new AbortController().signal,
		checkActive: async () => {},
		approvedKey: async ({ recipientUserId, publicKey, label }) => {
			if (refuse) throw new Error("cancelled");
			prompts.push(`${recipientUserId} ${publicKey} ${label}`);
			return publicKey;
		},
	};
	let calls = 0;
	const run = () =>
		replaceVaultKey(
			{
				replaceVaultKey: async ({ acceptedUnreadable }) => {
					calls += 1;
					accepted.push(acceptedUnreadable);
					const answer = answers.shift();
					if (!answer) throw new Error("asked once too often");
					return answer;
				},
			},
			{ run: (task) => task(gesture) },
			"vault",
			(userId) => `${userId}@example.com`,
			leaveUnreadable,
		);
	return { run, prompts, accepted, calls: () => calls };
}

describe("replacing a Vault key", () => {
	test("leads through every Member that has to be verified, also one who joined meanwhile", async () => {
		const { run, prompts, calls } = setup([
			unverified("ann", "bob"),
			unverified("cleo"),
			{ type: "vaultKeyReplaced", vaultId: "vault" },
		]);
		await run();
		expect(prompts).toEqual([
			"ann key-ann ann@example.com",
			"bob key-bob bob@example.com",
			"cleo key-cleo cleo@example.com",
		]);
		expect(calls()).toBe(3);
	});

	test("leaves entries that do not open behind only after the person has agreed to that number", async () => {
		const unreadable = (count: number): RuntimeVaultKeyReplacement => ({
			type: "vaultKeyLeavesUnreadable",
			vaultId: "vault",
			count,
		});
		const asked: number[] = [];
		const agreed = setup(
			[
				unreadable(2),
				unreadable(3),
				{ type: "vaultKeyReplaced", vaultId: "vault" },
			],
			false,
			async (count) => {
				asked.push(count);
				return true;
			},
		);
		expect(await agreed.run()).toBe(true);
		expect(asked).toEqual([2, 3]);
		expect(agreed.accepted).toEqual([0, 2, 3]);

		const declined = setup([unreadable(2)]);
		expect(await declined.run()).toBe(false);
		expect(declined.calls()).toBe(1);
	});

	test("does not ask Core again after a cancelled verification", async () => {
		const { run, calls } = setup([unverified("ann")], true);
		await expect(run()).rejects.toThrow("cancelled");
		expect(calls()).toBe(1);
	});
});
