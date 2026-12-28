import { afterEach, expect, mock, test } from "bun:test";
import { overwriteGetLocale } from "@bittery/i18n/paraglide/runtime";

let serverUrl = "";
mock.module("./auth-server", () => ({ getServerUrl: () => serverUrl }));
const { readShareKey, shareLinkApi, webApi } = await import("./share-link");

const realFetch = globalThis.fetch;
afterEach(() => {
	globalThis.fetch = realFetch;
});

test("the key of a share link stands behind the #", () => {
	const key = "a+b/c".padEnd(43, "A").concat("=");
	const link = `https://bittery.test/share/token#${key}`;
	expect(readShareKey(link)).toBe(key);
	// A chat has cut off the end. Such a link opens nothing, and trying would use it up.
	for (const length of [1, 2, 20])
		expect(readShareKey(link.slice(0, -length))).toBeNull();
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

test("recipient operations never carry cookies or follow redirects to a different host", async () => {
	serverUrl = "https://share.example";
	let options: RequestInit | undefined;
	let clientId: string | null = null;
	globalThis.fetch = mock(async (request: Request, init?: RequestInit) => {
		clientId = request.headers.get("Bittery-Client-Id");
		options = init;
		return Response.json({ valid: false, accessMode: "anyone" });
	}) as unknown as typeof fetch;
	await shareLinkApi().share.public("token");
	expect(clientId).toMatch(/^[a-f0-9-]{36}$/);
	expect(options).toMatchObject({ credentials: "omit", redirect: "error" });
});

test("the private Web app can store the door cookie and enter with it again", async () => {
	serverUrl = "https://private.example";
	const credentials: (RequestCredentials | undefined)[] = [];
	globalThis.fetch = mock(async (request: Request, init?: RequestInit) => {
		credentials.push(init?.credentials ?? request.credentials);
		return request.method === "POST"
			? new Response(null, { status: 204 })
			: Response.json({ address: serverUrl, shareLinksOpen: true });
	}) as unknown as typeof fetch;
	await webApi().door.open("synthetic");
	await webApi().door.address();
	expect(credentials).toEqual(["same-origin", "same-origin"]);
});
