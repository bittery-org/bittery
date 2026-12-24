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
const place = { tabId: 7, frameId: 3, documentId: "d" };

test("only the window itself is the window", () => {
	expect(asks(own("popup.html#/vault"))).toEqual({ kind: "window" });
	expect(asks({ ...own("popup.html"), tab, frameId: 0 })).toEqual({
		kind: "window",
	});
	expect(asks(own("passkey.html"))).toBeUndefined();
});

test("a page of the Extension inside a website is a card, also the window", () => {
	for (const page of ["popup.html", "passkey.html"])
		expect(asks({ ...own(page), tab, frameId: 3, documentId: "d" })).toEqual({
			kind: "card",
			...place,
		});
});

test("a website is a page, and one that the browser does not name is nobody", () => {
	const url = `https://shop.example/popup.html?${EXTENSION}/popup.html`;
	const website = { origin: "https://shop.example", url, tab, frameId: 3 };
	expect(asks({ ...website, documentId: "d" })).toEqual({
		kind: "page",
		...place,
	});
	expect(asks(website)).toBeUndefined();
	expect(asks({ ...website, origin: undefined })).toBeUndefined();
	expect(whoAsks(undefined, EXTENSION)).toBeUndefined();
});
