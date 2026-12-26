import { expect, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import type {
	AccountStatus,
	RuntimeErrorCode,
} from "@bittery/client-runtime/protocol";
import { createPasskeyDesk } from "../../src/runtime/passkey-desk";
import type {
	PasskeyOutcome,
	ToPasskeyWindow,
} from "../../src/runtime/passkey-messages";
import { until } from "../until";

const choice = {
	accountId: "account",
	itemId: "shop",
	title: "Shop",
	userName: "mira",
	vaultId: "home",
	vaultName: "Private",
	credentialId: "credential",
};
const assertion = {
	credentialId: "credential",
	clientDataJson: "client-data",
	authenticatorData: "data",
	signature: "signature",
	userHandle: "user",
};
const wanted = {
	kind: "use",
	challenge: "challenge",
	rpId: null,
	mustVerify: false,
	allowed: [],
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 5));

/** One end of a Port. The test plays the other one. */
function port<Received>() {
	const received: Received[] = [];
	const onMessage: ((message: unknown) => void)[] = [];
	const onDisconnect: (() => void)[] = [];
	let isClosed = false;
	return {
		received,
		isClosed: () => isClosed,
		say: (message: unknown) => {
			for (const listen of onMessage) listen(message);
		},
		leave: () => {
			for (const listen of onDisconnect) listen();
		},
		port: {
			postMessage: (message: Received) => received.push(message),
			disconnect: () => {
				isClosed = true;
			},
			onMessage: { addListener: (it: never) => onMessage.push(it) },
			onDisconnect: { addListener: (it: never) => onDisconnect.push(it) },
		} as unknown as chrome.runtime.Port,
	};
}

function setUp({
	access = "unlocked" as AccountStatus["access"],
	found = [choice],
	opens = true,
} = {}) {
	const calls: { name: string; input: unknown }[] = [];
	let failure: RuntimeErrorCode | undefined;
	const accounts = [{ accountId: "account", access }];
	const answer =
		<T>(name: string, value: T) =>
		async (...input: unknown[]) => {
			calls.push({ name, input });
			if (name !== "find" && failure !== undefined)
				throw new RuntimeRequestError(failure, "");
			return value;
		};
	const client = {
		session: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({ state: access, accounts }),
		}),
		findPasskeys: answer("find", found),
		findPasskeyPlaces: answer("find", found),
		usePasskey: answer("use", assertion),
		createPasskey: answer("create", null),
		recordActivity: async () => {},
	};
	const windows: number[] = [];
	const desk = createPasskeyDesk(
		client as never,
		async (tabId) => {
			windows.push(tabId);
			return opens;
		},
		40,
	);
	const website = async (question: unknown = wanted, tabId = 7) => {
		const end = port<PasskeyOutcome>();
		desk.serveWebsite(end.port, { origin: "https://shop.example", tabId });
		end.say(question);
		await settle();
		return end;
	};
	const window = () => {
		const end = port<ToPasskeyWindow>();
		desk.serveWindow(end.port);
		return end;
	};
	const failWith = (code: RuntimeErrorCode) => {
		failure = code;
	};
	return { desk, calls, windows, website, window, failWith };
}

const choose = { type: "choose", choice, masterPassword: null };

test("the website gets a signature only after the person chose", async () => {
	const { website, window, windows, calls } = setUp();
	const shop = await website({ ...wanted, origin: "https://bank.example" });
	expect(shop.received).toEqual([]);
	expect(windows).toEqual([7]);
	const person = window();
	expect(person.received).toEqual([
		{
			type: "asked",
			// The origin is the one of the Port, and nothing else came along.
			asked: { origin: "https://shop.example", question: wanted as never },
		},
	]);
	person.say(choose);
	await settle();
	expect(shop.received).toEqual([{ type: "used", assertion }]);
	expect(person.isClosed()).toBe(true);
	expect(calls.at(-1)?.input[0 as never]).toBe("account" as never);
	expect(calls.at(-1)?.input[1 as never]).toEqual({
		origin: "https://shop.example",
		challenge: "challenge",
		rpId: null,
		masterPassword: null,
		itemId: "shop",
		credentialId: "credential",
	} as never);
});

test("without a passkey, a window or a question that fits, the browser asks", async () => {
	const nothing = setUp({ found: [] });
	expect((await nothing.website()).received).toEqual([{ type: "browser" }]);
	expect(nothing.windows).toEqual([]);

	const signedOut = setUp({ found: [], access: "signedOut" });
	expect((await signedOut.website()).received).toEqual([{ type: "browser" }]);

	const closed = setUp({ opens: false });
	expect((await closed.website()).received).toEqual([{ type: "browser" }]);

	const strange = setUp();
	for (const question of [
		null,
		{ ...wanted, challenge: 1 },
		{ ...wanted, allowed: ["x".repeat(70_000)] },
	])
		expect((await strange.website(question)).received).toEqual([
			{ type: "browser" },
		]);
	expect(strange.windows).toEqual([]);
});

test("a window that never appears does not keep the website waiting", async () => {
	const { website } = setUp();
	const shop = await website();
	await until(() => shop.received.length);
	expect(shop.received).toEqual([{ type: "browser" }]);
});

test("closing the window is a no, and another device is the browser", async () => {
	const { website, window } = setUp();
	const first = await website();
	window().leave();
	await settle();
	expect(first.received).toEqual([{ type: "refused" }]);

	const second = await website();
	window().say({ type: "browser" });
	await settle();
	expect(second.received).toEqual([{ type: "browser" }]);
});

test("a website that leaves takes its question along", async () => {
	const { website, window, calls } = setUp();
	const shop = await website();
	const person = window();
	shop.leave();
	await settle();
	expect(person.isClosed()).toBe(true);
	person.say(choose);
	await settle();
	expect(calls.filter(({ name }) => name === "use")).toEqual([]);
	expect(shop.received).toEqual([]);
	expect(window().received).toEqual([{ type: "asked", asked: null }]);
});

test("nobody pushes away the question that a person looks at", async () => {
	const { website, window } = setUp();
	const shop = await website();
	const person = window();
	const other = await website(wanted, 8);
	expect(other.received).toEqual([{ type: "browser" }]);
	person.say(choose);
	await settle();
	expect(shop.received).toEqual([{ type: "used", assertion }]);
});

test("a wrong master password asks again, and a Lock ends it", async () => {
	const { website, window, failWith } = setUp();
	const shop = await website();
	const person = window();
	failWith("CREDENTIALS_REJECTED");
	person.say({ ...choose, masterPassword: "wrong" });
	await settle();
	expect(person.received.at(-1)).toEqual({ type: "wrongPassword" });
	expect(shop.received).toEqual([]);
	failWith("AUTHENTICATION_REQUIRED");
	person.say(choose);
	await settle();
	expect(shop.received).toEqual([{ type: "browser" }]);
});

test("a tab keeps only a few Ports open", async () => {
	const { desk, website } = setUp();
	const open = await Promise.all([1, 2, 3, 4].map(() => website()));
	const tooMany = port();
	desk.serveWebsite(tooMany.port, { origin: "https://shop.example", tabId: 7 });
	expect(tooMany.isClosed()).toBe(true);
	open[0]?.leave();
	const next = port();
	desk.serveWebsite(next.port, { origin: "https://shop.example", tabId: 7 });
	expect(next.isClosed()).toBe(false);
});
