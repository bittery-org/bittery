import { expect, test } from "bun:test";
import type { ShownForm } from "../../src/lib/field-detection/shown";
import { createShownDesk } from "../../src/runtime/shown-desk";

const form: ShownForm = { form: "two fields", userName: 0, password: 1 };

function setUp() {
	const kept = new Map<string, string>();
	const desk = createShownDesk({
		getItem: (key) => kept.get(key) ?? null,
		setItem: (key, value) => void kept.set(key, value),
		removeItem: (key) => void kept.delete(key),
	});
	/** What the page at this address hears. The browser names the address, whatever the page says. */
	const ask = (url: string | undefined, message: unknown) => {
		const heard: unknown[] = [];
		let isClosed = false;
		desk.serveWebsite({
			sender: { url },
			postMessage: (it: unknown) => heard.push(it),
			disconnect: () => {
				isClosed = true;
			},
			onMessage: { addListener: (say: (it: unknown) => void) => say(message) },
		} as unknown as chrome.runtime.Port);
		return { heard: heard[0], isClosed };
	};
	const read = (url: string) => ask(url, { type: "read" }).heard;
	return { ask, read, kept, desk };
}

test("what somebody showed counts for exactly this address", () => {
	const { ask, read, kept } = setUp();
	const page = "https://bank.example/login";
	ask(`${page}?token=secret#more`, { type: "remember", form });
	expect(read(page)).toEqual([form]);
	expect(read(`${page}?other`)).toEqual([form]);
	expect([...kept.values()].join()).not.toContain("secret");
	for (const other of [
		"https://bank.example/",
		"https://bank.example/login/2",
		"http://bank.example/login",
		"https://www.bank.example/login",
	])
		expect(read(other)).toEqual([]);
	expect(ask(undefined, { type: "read" })).toEqual({
		heard: undefined,
		isClosed: true,
	});
});

test("somebody can show it again, and an address may have a few forms", () => {
	const { ask, read } = setUp();
	const page = "https://bank.example/login";
	ask(page, { type: "remember", form });
	ask(page, { type: "remember", form: { ...form, password: 2 } });
	expect(read(page)).toEqual([{ ...form, password: 2 }]);
	for (let number = 0; number < 9; number += 1)
		ask(page, { type: "remember", form: { ...form, form: `${number}` } });
	expect(read(page)).toHaveLength(4);
});

test("a page can keep nothing else there", () => {
	const { ask, read } = setUp();
	const page = "https://bank.example/login";
	for (const wrong of [
		null,
		{ ...form, form: "a".repeat(4_001) },
		{ ...form, userName: "0" },
		{ ...form, password: -1 },
	])
		expect(ask(page, { type: "remember", form: wrong }).isClosed).toBe(true);
	ask(page, { type: "remember", form: { ...form, more: "x" } });
	expect(read(page)).toEqual([form]);
});

test("without an Account nothing stays", () => {
	const { ask, desk, kept } = setUp();
	ask("https://bank.example/login", { type: "remember", form });
	desk.forget();
	expect(kept.size).toBe(0);
});
