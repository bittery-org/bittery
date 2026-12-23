import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import {
	LOADING_SESSION,
	type RuntimeSessionState,
} from "@bittery/client-runtime/client";
import { keepTabCurrent, reportActivity } from "./tab-lifecycle";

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
		recheckDevice: mock(async () => ({
			restartRequired: false,
			behind: false,
		})),
		networkReturned: mock(async () => {}),
		recordActivity: mock(async () => {}),
	};
}

test("a page that comes back stays empty until Core has answered, and without an answer starts again", async () => {
	const runtime = client("unlocked");
	const answer = Promise.withResolvers<{
		restartRequired: boolean;
		behind: boolean;
	}>();
	runtime.recheckDevice.mockImplementationOnce(() => answer.promise);
	const restart = mock(() => {});
	keepTabCurrent(runtime, () => {}, restart);

	show("hidden");
	show("visible");
	expect(document.body.style.opacity).toBe("0");
	answer.resolve({ restartRequired: false, behind: false });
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

test("changes that arrive while Core looks are looked at once more, not one by one", async () => {
	const runtime = client("locked");
	let changed = () => {};
	keepTabCurrent(runtime, (listener) => {
		changed = listener;
	});
	for (let change = 0; change < 5; change += 1) changed();
	await Bun.sleep(0);
	expect(runtime.recheckDevice.mock.calls.length).toBeLessThanOrEqual(2);
});

test("a busy Core is asked again once, however many changes came", async () => {
	const runtime = client("unlocked");
	runtime.recheckDevice.mockImplementation(async () => ({
		restartRequired: false,
		behind: true,
	}));
	let changed = () => {};
	keepTabCurrent(runtime, (listener) => {
		changed = listener;
	});
	for (let change = 0; change < 3; change += 1) {
		changed();
		await Bun.sleep(0);
	}
	await Bun.sleep(1_100);
	expect(runtime.recheckDevice).toHaveBeenCalledTimes(4);
});

test("Core hears at once that the browser is online again", () => {
	const runtime = client("locked");
	keepTabCurrent(runtime, () => {});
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
