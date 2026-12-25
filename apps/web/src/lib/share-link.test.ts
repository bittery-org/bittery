import { afterEach, expect, mock, test } from "bun:test";
import { overwriteGetLocale } from "@bittery/i18n/paraglide/runtime";

let serverUrl = "";
mock.module("./auth-server", () => ({ getServerUrl: () => serverUrl }));
const { readShareKey, shareLinkApi } = await import("./share-link");

const realFetch = globalThis.fetch;
afterEach(() => {
	globalThis.fetch = realFetch;
});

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

test("the code comes in the language of the page, not of the browser", async () => {
	serverUrl = "https://bittery.example";
	const spoken: (string | null)[] = [];
	globalThis.fetch = mock(async (input: RequestInfo | URL) => {
		spoken.push(new Request(input).headers.get("Accept-Language"));
		return Response.json({ success: true, message: "" }, { status: 202 });
	}) as unknown as typeof fetch;
	for (const language of ["de", "en"] as const) {
		overwriteGetLocale(() => language);
		await shareLinkApi().share.verifyEmail("token", {
			email: "mira@home.example",
		});
	}
	expect(spoken).toEqual(["de", "en"]);
});
