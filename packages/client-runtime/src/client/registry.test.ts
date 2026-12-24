import { describe, expect, test } from "bun:test";
import { createFakeRuntimeTransport, createManualClock } from "../testing";
import { createRuntimeClient } from "./index";

function itemsProjection(accountId: string, title: string) {
	return {
		type: "items" as const,
		value: {
			accountId,
			replicaRevision: "1",
			nextVaultColor: "teal" as const,
			vaults: [],
			items: [
				{
					itemId: "item-1",
					accountId,
					vaultId: "vault-1",
					data: { category: "login" as const, data: { title } },
					status: "authoritative" as const,
					favorite: false,
					createdAt: "2026-08-23T00:00:00Z",
					updatedAt: "2026-08-23T00:00:00Z",
					changedBy: { type: "you" as const },
				},
			],
		},
	};
}

describe("observation registry", () => {
	test("mints observation ids instead of deriving them from the Account", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });

		const items = client.items("account-1");
		const status = client.status("account-1");
		items.subscribe(() => undefined);
		status.subscribe(() => undefined);
		await transport.settled();

		const ids = transport.openObservations().map((open) => open.observationId);
		expect(ids).toHaveLength(2);
		expect(new Set(ids).size).toBe(2);
		for (const id of ids) {
			expect(id).not.toContain("account-1");
		}
	});

	test("returns one store per logical observation and one transport observation", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });

		expect(client.items("account-1")).toBe(client.items("account-1"));
		expect(client.items("account-1")).not.toBe(client.items("account-2"));

		const store = client.items("account-1");
		const first: string[] = [];
		const second: string[] = [];
		const stopFirst = store.subscribe(() => {
			const snapshot = store.getSnapshot();
			if (snapshot.state === "ready")
				first.push(snapshot.value.items[0]?.data.data.title ?? "");
		});
		const stopSecond = store.subscribe(() => {
			const snapshot = store.getSnapshot();
			if (snapshot.state === "ready")
				second.push(snapshot.value.items[0]?.data.data.title ?? "");
		});
		await transport.settled();

		expect(transport.openObservations()).toHaveLength(1);
		transport.publish(itemsProjection("account-1", "first"));
		expect(first).toEqual(["first"]);
		expect(second).toEqual(["first"]);

		stopSecond();
		await transport.settled();
		transport.publish(itemsProjection("account-1", "second"));
		expect(first).toEqual(["first", "second"]);
		expect(transport.openObservations()).toHaveLength(1);

		stopFirst();
	});

	test("caches a frozen snapshot between publishes", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		expect(store.getSnapshot()).toBe(store.getSnapshot());
		expect(store.getSnapshot().state).toBe("idle");
		expect(Object.isFrozen(store.getSnapshot())).toBe(true);

		store.subscribe(() => undefined);
		expect(store.getSnapshot().state).toBe("loading");
		await transport.settled();

		transport.publish(itemsProjection("account-1", "first"));
		const ready = store.getSnapshot();
		expect(ready.state).toBe("ready");
		expect(store.getSnapshot()).toBe(ready);
		expect(Object.isFrozen(ready)).toBe(true);
	});

	test("keeps the Vaults that an update leaves out", async () => {
		const transport = createFakeRuntimeTransport({ deferUnobserve: true });
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");
		const shown = () => {
			const snapshot = store.getSnapshot();
			return snapshot.state === "ready"
				? {
						titles: snapshot.value.items.map((item) => item.data.data.title),
						vaults: snapshot.value.vaults.map((vault) => vault.name),
					}
				: snapshot.state;
		};
		const vault = {
			vaultId: "vault-1",
			name: "Customers",
			vaultType: "team" as const,
			role: "owner" as const,
			keyRotationDue: false,
			members: [],
			color: "teal" as const,
		};
		const frame = (title: string) => itemsProjection("account-1", title).value;
		const update = (title: string) => {
			const { accountId, replicaRevision, items } = frame(title);
			const value = { accountId, replicaRevision, items };
			transport.publish({
				type: "itemsUpdate",
				value: { ...value, unreadable: [], unsaved: [] },
			});
		};

		const stop = store.subscribe(() => undefined);
		await transport.settled();
		// Nothing is known about the Vaults yet.
		update("too early");
		expect(shown()).toBe("loading");
		transport.publish({
			type: "items",
			value: { ...frame("first"), vaults: [vault] },
		});
		update("second");
		expect(shown()).toEqual({ titles: ["second"], vaults: ["Customers"] });

		// Somebody looks again before the observation was closed, and it goes on.
		stop();
		clock.runPending();
		store.subscribe(() => undefined);
		expect(shown()).toEqual({ titles: ["second"], vaults: ["Customers"] });
		await transport.settled();
		update("third");
		expect(shown()).toEqual({ titles: ["third"], vaults: ["Customers"] });
	});

	test("keeps subscribe and getSnapshot stable across publishes", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");
		const { subscribe, getSnapshot } = store;

		const stop = store.subscribe(() => undefined);
		await transport.settled();
		transport.publish(itemsProjection("account-1", "first"));

		expect(client.items("account-1").subscribe).toBe(subscribe);
		expect(client.items("account-1").getSnapshot).toBe(getSnapshot);
		stop();
	});

	test("defers and cancels teardown, so a release/retain pair posts nothing", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		const stop = store.subscribe(() => undefined);
		await transport.settled();
		expect(
			transport.calls.filter((call) => call.type === "observe"),
		).toHaveLength(1);

		stop();
		const restart = store.subscribe(() => undefined);
		await transport.settled();
		clock.runPending();
		await transport.settled();

		expect(
			transport.calls.filter((call) => call.type === "observe"),
		).toHaveLength(1);
		expect(
			transport.calls.filter((call) => call.type === "unobserve"),
		).toHaveLength(0);
		expect(transport.openObservations()).toHaveLength(1);
		restart();
	});

	test("collapses a synchronous unsubscribe/resubscribe into no transport traffic", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		const first = store.subscribe(() => undefined);
		first();
		const second = store.subscribe(() => undefined);
		await transport.settled();
		clock.runPending();
		await transport.settled();

		expect(transport.calls.map((call) => call.type)).toEqual(["observe"]);
		second();
	});

	test("serializes per-key work, so observe never overtakes a pending unobserve", async () => {
		const transport = createFakeRuntimeTransport({ deferUnobserve: true });
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		const stop = store.subscribe(() => undefined);
		await transport.settled();
		stop();
		clock.runPending();
		await Promise.resolve();

		// The unobserve is in flight; a new consumer arrives before it answers.
		const restart = store.subscribe(() => undefined);
		await Promise.resolve();
		expect(transport.calls.map((call) => call.type)).toEqual([
			"observe",
			"unobserve",
		]);

		transport.resolveUnobserve();
		await transport.settled();

		expect(transport.calls.map((call) => call.type)).toEqual([
			"observe",
			"unobserve",
			"observe",
		]);
		expect(transport.openObservations()).toHaveLength(1);
		restart();
	});

	test("keeps the last snapshot through the grace window and drops it after", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		const stop = store.subscribe(() => undefined);
		await transport.settled();
		transport.publish(itemsProjection("account-1", "first"));
		stop();

		const inside = store.getSnapshot();
		expect(inside.state).toBe("ready");

		clock.runPending();
		await transport.settled();
		expect(store.getSnapshot().state).toBe("idle");
		expect(transport.openObservations()).toHaveLength(0);
	});

	test("reports a failed observation with its Runtime error code", async () => {
		const transport = createFakeRuntimeTransport();
		transport.failObservations({
			code: "ACCOUNT_MISSING",
			message: "no account",
		});
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		store.subscribe(() => undefined);
		await transport.settled();

		const snapshot = store.getSnapshot();
		expect(snapshot).toEqual({ state: "failed", code: "ACCOUNT_MISSING" });
	});

	test("drops a projection published after teardown", async () => {
		const transport = createFakeRuntimeTransport();
		const clock = createManualClock();
		const client = createRuntimeClient({ transport, schedule: clock.schedule });
		const store = client.items("account-1");

		const stop = store.subscribe(() => undefined);
		await transport.settled();
		const [open] = transport.openObservations();
		stop();
		clock.runPending();
		await transport.settled();

		transport.publish(
			itemsProjection("account-1", "late"),
			open?.observationId,
		);
		expect(store.getSnapshot().state).toBe("idle");
	});
});

test("Operations observations share identity, isolate Accounts and retain terminal progress", async () => {
	const transport = createFakeRuntimeTransport();
	const client = createRuntimeClient({ transport });
	const first = client.operations("account-1");
	const second = client.operations("account-2");
	expect(first).toBe(client.operations("account-1"));
	const stop = first.subscribe(() => undefined);
	const stopOther = second.subscribe(() => undefined);
	await transport.settled();
	transport.publish({
		type: "operations",
		value: {
			accountId: "account-1",
			replicaRevision: "2",
			operations: [
				{
					operationId: "import-1",
					kind: "importItems",
					resolution: "pending",
					importedCount: null,
					rejectionCode: null,
				},
			],
		},
	});
	expect(first.getSnapshot().state).toBe("ready");
	expect(second.getSnapshot().state).toBe("loading");
	transport.publish({
		type: "operations",
		value: {
			accountId: "account-1",
			replicaRevision: "3",
			operations: [
				{
					operationId: "import-1",
					kind: "importItems",
					resolution: "applied",
					importedCount: 200,
					rejectionCode: null,
				},
			],
		},
	});
	const resolved = first.getSnapshot();
	expect(
		resolved.state === "ready" && resolved.value.operations[0]?.importedCount,
	).toBe(200);
	stop();
	stopOther();
});

test("terminal observation error during installation clears data without retrying a retained store", async () => {
	const transport = createFakeRuntimeTransport();
	const clock = createManualClock();
	const observe = transport.observe.bind(transport);
	let terminal: ((error: unknown) => void) | undefined;
	let acknowledge!: () => void;
	const held = new Promise<void>((resolve) => {
		acknowledge = resolve;
	});
	transport.observe = async (...args) => {
		terminal = args[3]?.onError;
		await observe(...args);
		await held;
	};
	const client = createRuntimeClient({ transport, schedule: clock.schedule });
	const store = client.items("account-1");
	const release = store.subscribe(() => undefined);
	await transport.settled();
	transport.publish(itemsProjection("account-1", "accepted snapshot"));
	expect(store.getSnapshot().state).toBe("ready");
	terminal?.({ code: "closed" });
	expect(store.getSnapshot()).toEqual({
		state: "failed",
		code: "RUNTIME_CLOSED",
	});
	acknowledge();
	await transport.settled();
	transport.publish(itemsProjection("account-1", "late plaintext"));
	const releaseSecond = store.subscribe(() => undefined);
	await transport.settled();
	expect(store.getSnapshot()).toEqual({
		state: "failed",
		code: "RUNTIME_CLOSED",
	});
	expect(
		transport.calls.filter((call) => call.type === "observe"),
	).toHaveLength(1);
	releaseSecond();
	release();
	clock.runPending();
	await transport.settled();
});

test("late terminal errors cannot poison released or replacement observation identities", async () => {
	const transport = createFakeRuntimeTransport();
	const clock = createManualClock();
	const observe = transport.observe.bind(transport);
	const terminals: Array<((error: unknown) => void) | undefined> = [];
	transport.observe = async (...args) => {
		terminals.push(args[3]?.onError);
		await observe(...args);
	};
	const client = createRuntimeClient({ transport, schedule: clock.schedule });
	const store = client.items("account-1");
	const release = store.subscribe(() => undefined);
	await transport.settled();
	transport.publish(itemsProjection("account-1", "first"));
	release();
	clock.runPending();
	await transport.settled();
	terminals[0]?.({ code: "closed" });
	expect(store.getSnapshot()).toEqual({ state: "idle" });
	const releaseNext = store.subscribe(() => undefined);
	await transport.settled();
	transport.publish(itemsProjection("account-1", "replacement"));
	const replacement = store.getSnapshot();
	expect(replacement.state).toBe("ready");
	terminals[0]?.({ code: "closed" });
	expect(store.getSnapshot()).toBe(replacement);
	expect(
		transport.calls.filter((call) => call.type === "observe"),
	).toHaveLength(2);
	terminals[1]?.({ code: "cancelled" });
	expect(store.getSnapshot()).toEqual({ state: "failed", code: "CANCELLED" });
	releaseNext();
	clock.runPending();
	await transport.settled();
});

test("terminal loss after release grace preserves Idle while installation ACK is held", async () => {
	const transport = createFakeRuntimeTransport();
	const clock = createManualClock();
	const observe = transport.observe.bind(transport);
	let terminal: ((error: unknown) => void) | undefined;
	let acknowledge!: () => void;
	const held = new Promise<void>((resolve) => {
		acknowledge = resolve;
	});
	transport.observe = async (...args) => {
		terminal = args[3]?.onError;
		await observe(...args);
		await held;
	};
	const client = createRuntimeClient({ transport, schedule: clock.schedule });
	const store = client.items("account-1");
	const release = store.subscribe(() => undefined);
	await transport.settled();
	transport.publish(itemsProjection("account-1", "original"));
	expect(store.getSnapshot().state).toBe("ready");
	release();
	clock.runPending();
	expect(store.getSnapshot()).toEqual({ state: "idle" });
	terminal?.({ code: "closed" });
	const afterLoss = store.getSnapshot();
	acknowledge();
	await transport.settled();
	transport.publish(itemsProjection("account-1", "late"));
	expect(afterLoss).toEqual({ state: "idle" });
	expect(store.getSnapshot()).toEqual({ state: "idle" });
	expect(
		transport.calls.filter((call) => call.type === "observe"),
	).toHaveLength(1);
});
