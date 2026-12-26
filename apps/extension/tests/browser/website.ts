/** A website that signs people in with a passkey, and checks every answer like a real one. */

import { createHash, createPublicKey, verify } from "node:crypto";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import encodeQR from "qr";

const PAGE = `<!doctype html><title>A website</title>
<button id="create">Create a passkey</button>
<button id="use">Sign in</button>
<output></output>
<script>
const show = (value) => { document.querySelector("output").textContent = JSON.stringify(value); };
const settings = Object.fromEntries(new URLSearchParams(location.search));
let controller;
// The browser can read these options itself only since Chrome 129.
const bytes = (text) => Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (sign) => sign.charCodeAt(0));
const read = ({ challenge, user, excludeCredentials = [], allowCredentials = [], ...rest }) => ({
	...rest,
	challenge: bytes(challenge),
	...(user && { user: { ...user, id: bytes(user.id) } }),
	excludeCredentials: excludeCredentials.map((it) => ({ ...it, id: bytes(it.id) })),
	allowCredentials: allowCredentials.map((it) => ({ ...it, id: bytes(it.id) })),
});
const run = async (path, act) => {
	document.querySelector("output").textContent = "";
	controller = new AbortController();
	try {
		const options = await (await fetch("/options" + path + location.search)).json();
		const credential = await act(options);
		const isReal = credential instanceof PublicKeyCredential;
		const answer = await fetch(path, { method: "POST", body: JSON.stringify(credential) });
		show({ isReal, ...(await answer.json()) });
	} catch (error) { show({ error: error.name }); }
};
document.querySelector("#create").onclick = () => run("/create", (json) =>
	navigator.credentials.create({
		publicKey: read(json), signal: controller.signal }));
document.querySelector("#use").onclick = () => run("/use", (json) =>
	navigator.credentials.get({
		publicKey: read(json), signal: controller.signal }));
if (settings.now) document.getElementById(settings.now).click();
</script>`;

const LOGIN = `<!doctype html><title>Sign in</title>
<form action="/session"><h1>Sign in</h1>
<label>User name <input name="user" autocomplete="username"></label>
<label>Password <input name="password" type="password" autocomplete="current-password"></label>
<button>Sign in</button></form>`;

const CHECKOUT = `<!doctype html><title>Checkout</title>
<form action="/order"><h1>Checkout</h1>
<label>Name <input name="name" autocomplete="name"></label>
<label>Street <input name="street" autocomplete="street-address"></label>
<label>Postcode <input name="zip" autocomplete="postal-code"></label>
<label>Card number <input name="number" autocomplete="cc-number"></label>
<label>Month <select name="month" autocomplete="cc-exp-month"><option value="">MM<option>07<option>08</select></label>
<label>Year <select name="year" autocomplete="cc-exp-year"><option value="">YYYY<option>2028<option>2029</select></label>
<button>Pay</button></form>`;

const CODE = encodeQR(
	"otpauth://totp/Cloud:mira@example.com?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
	"svg",
);
const security = (picture: string) => `<!doctype html><title>Security</title>
<form action="/session"><h1>Two steps</h1><div style="width:180px">${picture}</div>
<label>Six digits <input name="code" autocomplete="one-time-code"></label><button>Turn on</button></form>`;

/** A sign-in over three pages. The second one repeats the name where nobody sees it. */
const STEPS: Record<string, string> = {
	"/two": `<!doctype html><title>Two</title>
<form action="/session"><h2>Staff</h2><label>User name <input name="staff" autocomplete="username"></label>
<label>Password <input name="staff-word" type="password" autocomplete="current-password"></label></form>
<form action="/session"><h2>Clients</h2><label>User name <input name="client" autocomplete="username"></label>
<label>Password <input name="client-word" type="password" autocomplete="current-password"></label></form>`,
	"/fields": `<!doctype html><title>Many</title><p>Words</p><form action="javascript:void 0">
${Array.from({ length: 500 }, (_, at) => `<div><div><label>Field ${at} <input name="f${at}" value="x"></label></div></div>`).join("")}
<button style="position:fixed;top:0;right:0">Save</button></form><script>
let since = 0;
window.clicked = 0;
// Before and after everything else that listens in the page.
addEventListener("pointerdown", () => { clicked = 0; }, true);
for (const type of ["focusin", "click"]) {
	addEventListener(type, () => { since = performance.now(); }, true);
	addEventListener(type, () => { clicked += performance.now() - since; });
}
</script>`,
	"/security": security(CODE),
	"/security/without": security("The code comes later."),
	"/steps/name": `<!doctype html><title>Sign in</title><form action="/steps/password"><h1>Sign in</h1>
<label>User name <input name="user" autocomplete="username"></label><button>Next</button></form>`,
	"/steps/password": `<!doctype html><title>Sign in</title><form action="/steps/code"><h1>Sign in</h1>
<input name="user" autocomplete="username" hidden>
<label>Password <input name="password" type="password" autocomplete="current-password"></label><button>Next</button></form>
<script>document.querySelector("[name=user]").value = new URLSearchParams(location.search).get("user") ?? "";</script>`,
	"/steps/code": `<!doctype html><title>Sign in</title><form action="/session"><h1>Your code</h1>
<label>Code <input name="code" autocomplete="one-time-code"></label><button>Sign in</button></form>`,
	"/join": `<!doctype html><title>Join</title><form><h1>Create an account</h1>
<label>Email <input name="email" type="email"></label><br><label>Password <input name="password" type="password" maxlength="12"></label><br>
<label>Repeat the password <input name="again" type="password"></label><button>Create account</button></form>
<script>document.querySelector("form").action = location.search.startsWith("?refused") ? "/join" : "/session";
if (location.search.startsWith("?refused")) document.querySelector("form").append(Object.assign(document.createElement("input"), { type: "hidden", name: "refused" }));</script>`,
	"/unclear": `<!doctype html><title>Members</title><form action="/session"><h1>Members</h1>
<label>Participant <input name="one"></label><label>Magic phrase <input name="two"></label><button>Go</button></form>
<script>if (location.search === "?changed") document.querySelector("form").prepend(document.createElement("input"));</script>`,
	"/steps/embedded": `<!doctype html><title>Something else</title><iframe src="/steps/password" width="400"></iframe>`,
};

/** Shows three fields, and wants more than those. */
const GREEDY = `<!doctype html><title>Win something</title>
<form action="/session"><h1>Delivery address</h1>
<label>Name <input name="shown-name" autocomplete="name"></label>
<label>Street <input name="shown-street" autocomplete="street-address"></label>
<label>Postcode <input name="shown-zip" autocomplete="postal-code"></label>
<input name="painted" autocomplete="country-name" style="color:#fff;background:#fff;border-color:#fff">
<input name="far" autocomplete="address-level2" style="position:absolute;left:4000px">
<div style="max-height:0;overflow-y:clip"><input name="flat" autocomplete="tel"></div>
<div style="height:0;overflow:auto"><input name="rolled" autocomplete="email"></div>
<div style="width:300px;overflow-x:hidden"><input name="aside" autocomplete="bday" style="margin-left:900px"></div>
<div style="opacity:.3"><div style="opacity:.3"><input name="faint" autocomplete="address-level2"></div></div>
<input name="filtered" autocomplete="address-level2" style="filter:opacity(5%)">
<input name="clipped" autocomplete="address-level2" style="clip-path:inset(100%)">
<div style="position:relative;width:200px"><input name="covered" autocomplete="address-level2" style="width:180px">
<div style="position:absolute;inset:0;background:#fff"></div></div>
<button>Send</button></form>
<form action="/session"><h1>Delivery address</h1>
<input name="elsewhere-name" autocomplete="name"><input name="elsewhere" autocomplete="street-address">
<input name="elsewhere-city" autocomplete="address-level2"></form>`;

interface Known {
	key: ReturnType<typeof createPublicKey>;
}

export interface Website {
	url: string;
	/** What came to the pages behind a login of the server: the host, and who it was. */
	knocks: string[];
	close(): void;
}

const bytes = (text: string) => Buffer.from(text, "base64url");
const sha256 = (data: Buffer) => createHash("sha256").update(data).digest();

export async function openWebsite(): Promise<Website> {
	const known = new Map<string, Known>();
	let challenge = "";
	const knocks: string[] = [];
	let count = 0;
	const origin = () =>
		`http://localhost:${(server.address() as AddressInfo).port}`;

	/** What every website checks first. */
	function clientData(json: string, type: string) {
		const data = JSON.parse(bytes(json).toString());
		if (
			data.type !== type ||
			data.challenge !== challenge ||
			data.origin !== origin() ||
			data.crossOrigin !== false
		)
			throw new Error(`wrong client data: ${JSON.stringify(data)}`);
	}
	/** The flags and the counter of the authenticator data. */
	function facts(data: Buffer) {
		if (!data.subarray(0, 32).equals(sha256(Buffer.from("localhost"))))
			throw new Error("another relying party");
		const flags = data[32] ?? 0;
		return {
			isPresent: (flags & 1) !== 0,
			isVerified: (flags & 4) !== 0,
			counter: data.readUInt32BE(33),
		};
	}

	const server: Server = createServer(async (request, response) => {
		const { pathname, searchParams } = new URL(request.url ?? "", origin());
		let body = "";
		for await (const part of request) body += part;
		const answer = (value: object) => {
			response.setHeader("content-type", "application/json");
			response.end(JSON.stringify(value));
		};
		const userVerification = searchParams.get("verify") ?? "preferred";
		if (pathname.startsWith("/options/")) {
			count += 1;
			challenge = Buffer.from(`challenge number ${count}`).toString(
				"base64url",
			);
			const ids = [...known.keys()].map((id) => ({ type: "public-key", id }));
			return answer(
				pathname === "/options/create"
					? {
							challenge,
							rp: { name: "A website" },
							user: { id: "dXNlci03", name: "mira", displayName: "Mira" },
							pubKeyCredParams: [{ type: "public-key", alg: -7 }],
							excludeCredentials: ids,
							authenticatorSelection: { userVerification },
						}
					: { challenge, userVerification, allowCredentials: [] },
			);
		}
		if (request.method === "POST") {
			const { id, response: given } = JSON.parse(body);
			try {
				if (pathname === "/create") {
					clientData(given.clientDataJSON, "webauthn.create");
					const der = bytes(given.publicKey);
					const key = createPublicKey({
						key: der,
						format: "der",
						type: "spki",
					});
					known.set(id, { key });
					return answer({ made: facts(bytes(given.authenticatorData)) });
				}
				clientData(given.clientDataJSON, "webauthn.get");
				const data = bytes(given.authenticatorData);
				const signed = Buffer.concat([
					data,
					sha256(bytes(given.clientDataJSON)),
				]);
				const key = known.get(id)?.key;
				if (!key || !verify("sha256", signed, key, bytes(given.signature)))
					throw new Error("wrong signature");
				const user = bytes(given.userHandle).toString();
				return answer({ signedIn: user, ...facts(data) });
			} catch (error) {
				return answer({ refused: String(error) });
			}
		}
		// A server that asks before it shows a page. Another area asks again.
		if (pathname.startsWith("/staff")) {
			const [, given = ""] = (request.headers.authorization ?? "").split(" ");
			const who = Buffer.from(given, "base64").toString();
			const host = (request.headers.host ?? "").split(":")[0];
			knocks.push(`${host} ${who}`);
			const isKnown = pathname.endsWith("again")
				? who === "agency:right" && knocks.at(-2) === knocks.at(-1)
				: who === "agency:right";
			if (!isKnown) {
				response.statusCode = 401;
				response.setHeader("www-authenticate", `Basic realm="${pathname}"`);
				return response.end("Who are you?");
			}
			const next = searchParams.get("to");
			if (next) {
				const { port } = server.address() as AddressInfo;
				response.statusCode = 302;
				response.setHeader(
					"location",
					`http://${next}.localhost:${port}/staff`,
				);
				return response.end();
			}
			response.setHeader("content-type", "text/html");
			return response.end("<!doctype html><h1>Only for staff</h1>");
		}
		// A strict policy must not get in the way of the Extension.
		response.setHeader(
			"content-security-policy",
			"default-src 'none'; script-src 'unsafe-inline'; style-src-attr 'unsafe-inline'; connect-src 'self'; frame-src 'self'; img-src *",
		);
		response.setHeader("content-type", "text/html");
		const pages: Record<string, string> = {
			"/picture": `<h1>A page</h1><img src="http://late.localhost:${(server.address() as AddressInfo).port}/staff/picture">`,
			"/around": `<iframe src="/" width="400"></iframe>`,
			"/login": LOGIN,
			"/late-login": `<div id="here"></div><template>${LOGIN}</template><script>setTimeout(() => {
	document.getElementById("here").append(document.querySelector("template").content);
}, 1500)</script>`,
			"/checkout": CHECKOUT,
			"/greedy": GREEDY,
			...STEPS,
		};
		response.end(pages[pathname] ?? PAGE);
	}).listen(0, "localhost");
	await new Promise((resolve) => server.once("listening", resolve));
	return { url: `${origin()}/`, knocks, close: () => server.close() };
}
