import { expect, test } from "bun:test";
import type { RuntimeVaultKeyReplacement } from "@bittery/client-runtime/client";
import { replaceVaultKey } from "./replace-vault-key";

const replaced = { type: "vaultKeyReplaced", vaultId: "vault" } as const;
const unreadable = (count: number) =>
	({ type: "vaultKeyLeavesUnreadable", vaultId: "vault", count }) as const;

function setup(answers: RuntimeVaultKeyReplacement[], agrees: boolean) {
	const accepted: number[] = [];
	const asked: number[] = [];
	const client = {
		replaceVaultKey: async (input: { acceptedUnreadable: number }) => {
			accepted.push(input.acceptedUnreadable);
			const answer = answers.shift();
			if (!answer) throw new Error("asked once too often");
			return answer;
		},
	};
	const run = () =>
		replaceVaultKey(client, "account", "vault", async (count) => {
			asked.push(count);
			return agrees;
		});
	return { run, accepted, asked };
}

test("entries that do not open stay behind only after the person has agreed to that number", async () => {
	const agreed = setup([unreadable(2), unreadable(3), replaced], true);
	expect(await agreed.run()).toBe(true);
	expect(agreed.asked).toEqual([2, 3]);
	expect(agreed.accepted).toEqual([0, 2, 3]);

	const declined = setup([unreadable(2)], false);
	expect(await declined.run()).toBe(false);
	expect(declined.accepted).toEqual([0]);
});
