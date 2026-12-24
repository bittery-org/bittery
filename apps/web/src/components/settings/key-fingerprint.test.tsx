import { afterEach, expect, mock, test } from "bun:test";
import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { useSyncExternalStore } from "react";

let snapshot: RuntimeSessionSnapshot;
let answer = () => {};
const listeners = new Set<() => void>();
const session = {
	getSnapshot: () => snapshot,
	subscribe(listener: () => void) {
		listeners.add(listener);
		return () => {
			listeners.delete(listener);
		};
	},
};
const client = {
	session: () => session,
	recipientKeyScope: async () => ({ scope: "generation-1" }),
	ownKeyFingerprint: () =>
		new Promise((resolve) => {
			answer = () => resolve({ userId: "user-a", fingerprint: "BVK1-A" });
		}),
};
const runtimeReact = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...runtimeReact,
	useRuntimeClient: () => client,
	useRuntimeSession: () =>
		useSyncExternalStore(session.subscribe, session.getSnapshot),
}));
const i18n = {
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
};
mock.module("@/providers/i18n-provider", () => i18n);
mock.module("@bittery/i18n/react", () => i18n);
const { RecipientKeyVerificationProvider } = await import("@bittery/app");
const { KeyFingerprint } = await import("./key-fingerprint");

afterEach(() => {
	cleanup();
	listeners.clear();
});

/** One Runtime status update; the Account stays the same unless the test says otherwise. */
const update = (change: Partial<RuntimeSessionSnapshot> = {}) =>
	act(async () => {
		snapshot = { ...snapshot, ...change } as RuntimeSessionSnapshot;
		for (const listener of [...listeners]) listener();
	});

async function request() {
	snapshot = {
		state: "unlocked",
		accountId: "account-a",
		accounts: [],
		waitingReason: null,
		code: null,
	};
	render(
		<RecipientKeyVerificationProvider>
			<KeyFingerprint />
		</RecipientKeyVerificationProvider>,
	);
	await act(async () => {
		fireEvent.click(screen.getByRole("button"));
	});
}
const shown = () => screen.queryByTestId("own-key-fingerprint")?.textContent;

test("a status update that changes nothing does not swallow the fingerprint", async () => {
	await request();
	await update();
	await act(async () => answer());
	expect(shown()).toBe("BVK1-A");
	await update();
	expect(shown()).toBe("BVK1-A");
});

test("locking hides the fingerprint, and unlocking does not bring it back", async () => {
	await request();
	await act(async () => answer());
	expect(shown()).toBe("BVK1-A");
	await update({ state: "locked" });
	expect(shown()).toBeUndefined();
	await update({ state: "unlocked" });
	expect(shown()).toBeUndefined();
});

test("an answer that arrives after another Account took over is refused", async () => {
	await request();
	await update({ accountId: "account-b" });
	await act(async () => answer());
	expect(shown()).toBeUndefined();
	expect(screen.getByRole("alert")).toBeDefined();
});
