import { describe, expect, test } from "bun:test";
import type { RuntimeVaultKeyReplacement } from "@bittery/client-runtime/client";
import type { VerifiedRecipientGesture } from "./recipient-key-verification";
import { replaceVaultKey } from "./replace-vault-key";

const unverified = (...userIds: string[]): RuntimeVaultKeyReplacement => ({
	type: "vaultKeyNeedsVerification",
	vaultId: "vault",
	members: userIds.map((userId) => ({ userId, publicKey: `key-${userId}` })),
});

function setup(answers: RuntimeVaultKeyReplacement[], refuse = false) {
	const prompts: string[] = [];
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
				replaceVaultKey: async () => {
					calls += 1;
					const answer = answers.shift();
					if (!answer) throw new Error("asked once too often");
					return answer;
				},
			},
			{ run: (task) => task(gesture) },
			"vault",
			(userId) => `${userId}@example.com`,
		);
	return { run, prompts, calls: () => calls };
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

	test("does not ask Core again after a cancelled verification", async () => {
		const { run, calls } = setup([unverified("ann")], true);
		await expect(run()).rejects.toThrow("cancelled");
		expect(calls()).toBe(1);
	});
});
