import { expect, mock, test } from "bun:test";

let serverUrl = "";
mock.module("./auth-server", () => ({ getServerUrl: () => serverUrl }));
const { readShareKey, shareLinkApi } = await import("./share-link");

test("the key of a share link stands behind the #", () => {
	expect(readShareKey("https://bittery.test/share/token#a+b/c=")).toBe(
		"a+b/c=",
	);
	expect(readShareKey("https://bittery.test/share/token#")).toBeNull();
	expect(readShareKey("https://bittery.test/share/token")).toBeNull();
});

test("over plain HTTP to another computer the page stands, and the request fails", async () => {
	serverUrl = "http://bittery.example";
	const api = shareLinkApi();
	await expect(api.share.public("token")).rejects.toThrow();
});
