import { expect, mock, test } from "bun:test";
import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";

let state: RuntimeSessionSnapshot["state"] = "loading";
let started = 0;
const listeners = new Set<() => void>();
mock.module("./runtime", () => ({
	startRuntime: () => {
		started += 1;
	},
	runtimeClient: {
		session: () => ({
			getSnapshot: () => ({ state }),
			subscribe: (listener: () => void) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
		}),
	},
}));
const { isUnlocked } = await import("./runtime-session");

test("a route waits for the first answer of the Runtime, which it starts itself", async () => {
	const answer = isUnlocked();
	expect(started).toBe(1);
	state = "unlocked";
	for (const listener of listeners) listener();
	expect(await answer).toBe(true);
	expect(listeners.size).toBe(0);
});

test("everything short of unlocked leads to the lock screen", async () => {
	for (state of ["unavailable", "missing", "signedOut", "locked"] as const)
		expect(await isUnlocked()).toBe(false);
});
