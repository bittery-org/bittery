import { expect, test } from "bun:test";
import { whoAsks } from "../../src/runtime/callers";

const EXTENSION = "chrome-extension://bittery";
const asks = (sender: Partial<chrome.runtime.MessageSender>) =>
	whoAsks(sender as chrome.runtime.MessageSender, EXTENSION);
const own = (page: string) => ({
	origin: EXTENSION,
	url: `${EXTENSION}/${page}`,
});
const tab = { id: 7, active: true } as chrome.tabs.Tab;

test("only the window itself is the window", () => {
	expect(asks(own("popup.html"))).toEqual({ kind: "window" });
	expect(asks(own("popup.html#/vault"))).toBeUndefined();
	expect(asks({ ...own("popup.html"), tab, frameId: 0 })).toBeUndefined();
	expect(asks(own("offscreen.html"))).toBeUndefined();
});

test("a website is known by what the browser says", () => {
	const url = `https://shop.example/popup.html?${EXTENSION}/popup.html`;
	const website = {
		origin: "https://shop.example",
		url,
		tab: { ...tab, url },
		frameId: 0,
		documentId: "doc",
		documentLifecycle: "active",
	};
	expect(asks(website)).toEqual({
		kind: "website",
		documentId: "doc",
		url,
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
	// The list is there to be embedded. It still has to know the id of what it shows.
	expect(asks({ ...own("list.html"), ...embedded })).toEqual({
		kind: "list",
		tabId: 7,
	});
	expect(asks({ ...own("list.html"), tab, frameId: 0 })).toBeUndefined();
	const fake = { origin, url: `${origin}/list.html`, ...embedded };
	expect(asks(fake)).toBeUndefined();
});

test("only the service worker speaks for the browser", () => {
	const url = `${EXTENSION}/service-worker-loader.js`;
	expect(asks({ url })).toEqual({ kind: "browser" });
	expect(asks({ url, tab, frameId: 0 })).toBeUndefined();
	expect(asks({ url: `${url}?` })).toBeUndefined();
	const origin = "https://shop.example";
	const fake = {
		origin,
		url: `${origin}/service-worker-loader.js`,
		tab: { ...tab, url: `${origin}/service-worker-loader.js` },
		documentId: "doc",
		documentLifecycle: "active",
	};
	expect(asks({ ...fake, frameId: 0 })).toMatchObject({ kind: "website" });
	expect(asks({ url: fake.url })).toBeUndefined();
});
