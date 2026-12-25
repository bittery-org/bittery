import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import {
	LOADING_SESSION,
	type RuntimeSessionState,
} from "@bittery/client-runtime/client";
import { keepCurrent, reportActivity } from "./keep-current";

const now = Date.now;
let visibility: DocumentVisibilityState = "visible";

beforeEach(() => {
	Object.defineProperty(document, "visibilityState", {
		configurable: true,
		get: () => visibility,
	});
	document.body.style.opacity = "";
});
afterEach(() => {
	Date.now = now;
});

function show(state: DocumentVisibilityState) {
	visibility = state;
	document.dispatchEvent(new window.Event("visibilitychange"));
}

function client(state: RuntimeSessionState) {
	const session = { ...LOADING_SESSION, state, accountId: "account" };
	return {
		session: () => ({
			getSnapshot: () => session,
			subscribe: () => () => {},
		}),
		recheckDevice: mock(async () => ({ restartRequired: false })),
		networkReturned: mock(async () => {}),
		recordActivity: mock(async () => {}),
	};
}

test("a page that comes back stays empty until Core has answered, and without an answer starts again", async () => {
	const runtime = client("unlocked");
	const answer = Promise.withResolvers<{ restartRequired: boolean }>();
	runtime.recheckDevice.mockImplementationOnce(() => answer.promise);
	const restart = mock(() => {});
	keepCurrent(runtime, { restart });

	show("hidden");
	show("visible");
	expect(document.body.style.opacity).toBe("0");
	answer.resolve({ restartRequired: false });
	await Bun.sleep(0);
	expect(document.body.style.opacity).toBe("");

	runtime.recheckDevice.mockImplementation(async () => {
		throw new Error("the Worker is gone");
	});
	show("hidden");
	show("visible");
	await Bun.sleep(0);
	expect(restart).toHaveBeenCalledTimes(1);
	expect(document.body.style.opacity).toBe("0");
});

test("a sleeping computer covers the page at once, and only a return or a click uncovers it", async () => {
	const runtime = client("unlocked");
	let away = (_isAway: boolean) => {};
	keepCurrent(runtime, {
		onAway: (listener) => {
			away = listener;
		},
	});
	away(true);
	expect(document.body.style.opacity).toBe("0");
	// The system can show the page behind its own lock.
	show("hidden");
	show("visible");
	await Bun.sleep(0);
	expect(document.body.style.opacity).toBe("0");
	away(false);
	await Bun.sleep(0);
	expect(document.body.style.opacity).toBe("");

	away(true);
	window.dispatchEvent(new window.Event("pointerdown"));
	await Bun.sleep(0);
	expect(document.body.style.opacity).toBe("");
});

test("changes that arrive while Core looks are looked at once more, not one by one", async () => {
	const runtime = client("locked");
	let changed = () => {};
	keepCurrent(runtime, {
		onChangeInAnotherTab: (listener) => {
			changed = listener;
		},
	});
	for (let change = 0; change < 5; change += 1) changed();
	await Bun.sleep(0);
	expect(runtime.recheckDevice.mock.calls.length).toBeLessThanOrEqual(2);
});

test("Core looks at the Server when somebody comes back to the window", () => {
	const runtime = client("unlocked");
	keepCurrent(runtime);
	document.dispatchEvent(new window.Event("visibilitychange"));
	expect(runtime.networkReturned).toHaveBeenCalledTimes(1);
});

test("Core hears at once that the browser is online again", () => {
	const runtime = client("locked");
	keepCurrent(runtime);
	window.dispatchEvent(new window.Event("online"));
	expect(runtime.networkReturned).toHaveBeenCalledTimes(1);
});

test("input is reported every few seconds, and only while the Account is open", () => {
	let time = 1_000_000;
	Date.now = () => time;
	const open = client("unlocked");
	const locked = client("locked");
	reportActivity(open);
	reportActivity(locked);
	for (let event = 0; event < 20; event += 1) {
		window.dispatchEvent(new window.Event("pointermove"));
		time += 1_000;
	}
	expect(open.recordActivity).toHaveBeenCalledTimes(4);
	expect(locked.recordActivity).not.toHaveBeenCalled();
});
