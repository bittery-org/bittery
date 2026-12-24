import { expect, test } from "bun:test";
import {
	LOADING_SESSION,
	type RuntimeSessionState,
} from "@bittery/client-runtime/client";
import { isUnlocked, requireUnlocked } from "./guard";

function client(first: RuntimeSessionState) {
	let state = first;
	const listeners = new Set<() => void>();
	const store = {
		getSnapshot: () => ({ ...LOADING_SESSION, state }),
		subscribe: (listener: () => void) => {
			listeners.add(listener);
			return () => void listeners.delete(listener);
		},
	};
	return {
		listeners,
		session: () => store,
		answer: (next: RuntimeSessionState) => {
			state = next;
			for (const listener of [...listeners]) listener();
		},
	};
}

test("a route waits for the first answer of the Runtime", async () => {
	const runtime = client("loading");
	const answer = isUnlocked(runtime);
	runtime.answer("unlocked");
	expect(await answer).toBe(true);
	expect(runtime.listeners.size).toBe(0);
});

test("everything short of unlocked leads to the lock page, and from there back", async () => {
	for (const state of [
		"unavailable",
		"missing",
		"signedOut",
		"locked",
	] as const)
		await expect(
			requireUnlocked(client(state), { href: "/team" }),
		).rejects.toMatchObject({
			options: { to: "/login", search: { redirect: "/team" } },
		});
	await requireUnlocked(client("unlocked"), { href: "/team" });
});
