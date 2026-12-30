import { expect, test } from "bun:test";
import type { RuntimeClient, ShownForm } from "@bittery/client-runtime/client";
import { createShownDesk } from "../../src/runtime/shown-desk";

const form: ShownForm = { form: "two fields", userName: 0, password: 1 };
const url = "https://bank.example/login?token=secret";
const website = { origin: "https://bank.example", tabId: 7, url };

function setUp({ access = "unlocked", isPointing = true } = {}) {
	const noted: unknown[] = [];
	const asked: string[] = [];
	const client = {
		session: () => ({
			getSnapshot: () => ({ accounts: [{ accountId: "a", access }] }),
		}),
		shownForms: async (address: string) => {
			asked.push(address);
			return [form];
		},
		noteShownForm: async (input: unknown) => noted.push(input),
	} as unknown as RuntimeClient;
	const desk = createShownDesk(client, ({ tabId }) =>
		isPointing && tabId === 7
			? { accountId: "b", cancel: () => {} }
			: undefined,
	);
	const ask = async (message: unknown, from = website) => {
		const heard: unknown[] = [];
		let isClosed = false;
		desk.serveWebsite(
			{
				// Where the document was loaded. The page has gone on since.
				sender: { url: "https://bank.example/" },
				postMessage: (it: unknown) => heard.push(it),
				disconnect: () => {
					isClosed = true;
				},
				onMessage: {
					addListener: (say: (it: unknown) => void) => say(message),
				},
			} as unknown as chrome.runtime.Port,
			from,
		);
		await new Promise((resolve) => setTimeout(resolve, 2));
		return { heard, isClosed };
	};
	return { ask, noted, asked };
}

test("a page hears what was shown at the address that the browser names", async () => {
	const { ask, asked, noted } = setUp({ isPointing: false });
	const { heard } = await ask({
		type: "read",
		address: "https://other.example",
	});
	expect(heard).toEqual([[form]]);
	expect(asked).toEqual([url]);
	expect(noted).toEqual([]);
});

test("while Bittery is locked the page hears that it can ask again", async () => {
	const { ask, asked } = setUp({ access: "locked" });
	expect((await ask({ type: "read" })).heard).toEqual([null]);
	expect(asked).toEqual([]);
});

test("a form is noted only while somebody shows it, for the Account they chose", async () => {
	const shown = setUp();
	const remember = { type: "remember", form: { ...form, more: "x" } };
	expect((await shown.ask(remember)).heard).toEqual([[form]]);
	expect(shown.noted).toEqual([{ accountId: "b", address: url, form }]);

	const nobody = setUp({ isPointing: false });
	expect((await nobody.ask(remember)).isClosed).toBe(true);
	const otherTab = await shown.ask(remember, { ...website, tabId: 8 });
	expect(otherTab.isClosed).toBe(true);
	for (const wrong of [
		null,
		{ ...form, form: 1 },
		{ ...form, userName: "0" },
		{ ...form, password: -1 },
	]) {
		const { isClosed } = await shown.ask({ type: "remember", form: wrong });
		expect(isClosed).toBe(true);
	}
	expect(nobody.noted).toEqual([]);
	expect(shown.noted).toHaveLength(1);
});
