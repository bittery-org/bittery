import { expect, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { finishVaultCreation } from "./vault-creation";

const VAULT = {
	accountId: "account-1",
	vaultId: "vault-1",
	operationId: "operation-1",
};
const PICTURE = new File([new Uint8Array([1])], "vault.png", {
	type: "image/png",
});

function runtimeWith(
	resolution: "pending" | "applied" | "rejected",
	setVaultImage: (input: unknown) => Promise<void> = async () => {},
) {
	const sent: unknown[] = [];
	const runtime = {
		operations: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({
				state: "ready",
				value: {
					operations: [{ operationId: VAULT.operationId, resolution }],
				},
			}),
		}),
		setVaultImage: async (input: unknown) => {
			sent.push(input);
			await setVaultImage(input);
		},
	} as unknown as RuntimeClient;
	return { runtime, sent };
}

test("the picture follows once the Vault exists", async () => {
	const { runtime, sent } = runtimeWith("applied");
	expect(await finishVaultCreation(runtime, VAULT, PICTURE)).toBe("created");
	expect(sent).toEqual([
		{ accountId: "account-1", vaultId: "vault-1", file: PICTURE },
	]);
});

test("a refused picture leaves a Vault without a picture", async () => {
	const { runtime } = runtimeWith("applied", async () => {
		throw new Error("refused");
	});
	expect(await finishVaultCreation(runtime, VAULT, PICTURE)).toBe(
		"withoutPicture",
	);
});

test("a refused Vault never gets a picture", async () => {
	const { runtime, sent } = runtimeWith("rejected");
	expect(await finishVaultCreation(runtime, VAULT, PICTURE)).toBe("rejected");
	expect(sent).toEqual([]);
});

test("a Vault that stays offline is only missing its picture", async () => {
	const { runtime, sent } = runtimeWith("pending");
	const offline = AbortSignal.timeout(1);
	expect(await finishVaultCreation(runtime, VAULT, PICTURE, offline)).toBe(
		"withoutPicture",
	);
	expect(await finishVaultCreation(runtime, VAULT, undefined, offline)).toBe(
		"created",
	);
	expect(sent).toEqual([]);
});
