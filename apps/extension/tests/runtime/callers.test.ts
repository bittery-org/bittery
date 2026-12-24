import { expect, test } from "bun:test";
import { whoAsks } from "../../src/runtime/callers";

const EXTENSION = "chrome-extension://bittery";
const asks = (sender: Partial<chrome.runtime.MessageSender>) =>
	whoAsks(sender as chrome.runtime.MessageSender, EXTENSION);
const own = (page: string) => ({
	origin: EXTENSION,
	url: `${EXTENSION}/${page}`,
});
const tab = { id: 7 } as chrome.tabs.Tab;

test("only the window itself is the window", () => {
	expect(asks(own("popup.html#/vault"))).toEqual({ kind: "window" });
	expect(asks({ ...own("popup.html"), tab, frameId: 0 })).toEqual({
		kind: "window",
	});
	expect(asks(own("offscreen.html"))).toBeUndefined();
});

test("a website is known by what the browser says", () => {
	const url = `https://shop.example/popup.html?${EXTENSION}/popup.html`;
	const website = { origin: "https://shop.example", url, tab, frameId: 0 };
	expect(asks(website)).toEqual({
		kind: "website",
		origin: "https://shop.example",
		tabId: 7,
	});
	expect(asks({ ...website, origin: undefined })).toBeUndefined();
	expect(asks({ ...website, tab: undefined })).toBeUndefined();
	expect(whoAsks(undefined, EXTENSION)).toBeUndefined();
});

test("what a website embeds asks for nobody, also the window", () => {
	const embedded = { tab, frameId: 3 };
	expect(asks({ ...own("popup.html"), ...embedded })).toBeUndefined();
	const origin = "https://shop.example";
	expect(asks({ origin, url: `${origin}/`, ...embedded })).toBeUndefined();
});
