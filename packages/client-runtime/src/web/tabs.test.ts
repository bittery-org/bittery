import { describe, expect, test } from "bun:test";
import { announceChanges, claimTab } from "./tabs";

/** The Web Locks of one browser. A page that closes gives up what it holds. */
class BrowserLocks {
	readonly #held = new Set<string>();

	page() {
		const own = new Set<string>();
		const request = async (
			name: string,
			_options: LockOptions,
			callback: (lock: Lock | null) => unknown,
		) => {
			if (this.#held.has(name)) return callback(null);
			this.#held.add(name);
			own.add(name);
			return callback({ name, mode: "exclusive" });
		};
		return {
			locks: { request } as unknown as LockManager,
			close: () => {
				for (const name of own) this.#held.delete(name);
			},
		};
	}
}

/** `sessionStorage`, which the browser copies into a duplicated tab. */
function tabStorage(entries: Iterable<[string, string]> = []) {
	const values = new Map(entries);
	return {
		values,
		storage: {
			getItem: (key: string) => values.get(key) ?? null,
			setItem: (key: string, value: string) => void values.set(key, value),
			clear: () => values.clear(),
		} as unknown as Storage,
	};
}

describe("claimTab", () => {
	test("a reload keeps the tab, and the number of a closed one is used again", async () => {
		const browser = new BrowserLocks();
		const first = browser.page();
		const second = browser.page();
		const firstStorage = tabStorage();
		const secondStorage = tabStorage();
		expect(await claimTab(firstStorage.storage, first.locks)).toBe("1");
		expect(await claimTab(secondStorage.storage, second.locks)).toBe("2");

		secondStorage.values.set("session", "of tab 2");
		second.close();
		const reloaded = browser.page();
		expect(await claimTab(secondStorage.storage, reloaded.locks)).toBe("2");
		expect(secondStorage.values.get("session")).toBe("of tab 2");

		first.close();
		expect(await claimTab(tabStorage().storage, browser.page().locks)).toBe(
			"1",
		);
	});

	test("a duplicated tab becomes another tab and forgets the copied Session", async () => {
		const browser = new BrowserLocks();
		const original = tabStorage();
		await claimTab(original.storage, browser.page().locks);
		original.values.set("session", "of tab 1");

		const copy = tabStorage(original.values);
		expect(await claimTab(copy.storage, browser.page().locks)).toBe("2");
		expect(copy.values.has("session")).toBe(false);
		expect(original.values.get("session")).toBe("of tab 1");
	});
});

test("only what is written is announced, and with the tab that wrote it", async () => {
	const heard: unknown[] = [];
	const otherTab = new BroadcastChannel("bittery:local-data");
	const arrived = new Promise<void>((resolve) => {
		otherTab.onmessage = (event: MessageEvent) => {
			heard.push(event.data);
			resolve();
		};
	});
	const executor = announceChanges(
		{ invoke: async () => '{"type":"loaded"}' },
		() => "3",
	);
	await executor.invoke('{"type":"load","accountId":"a"}');
	await executor.invoke('{"type":"loadHead","accountId":"a"}');
	await executor.invoke('{"type":"commit"}');
	await arrived;
	// A message about a read would only be on its way now.
	await Bun.sleep(20);
	otherTab.close();
	expect(heard).toEqual(["3"]);
});
