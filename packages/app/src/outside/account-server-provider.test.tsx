import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";
import { useState } from "react";
import { useAccountServer } from "./account-server";
import { AccountServerProvider } from "./account-server-provider";

const originalFetch = globalThis.fetch;
/** The Servers that are there, and what they allow. */
let servers: Record<string, string[]>;
let asked: string[];
/** Whether this Server lets everybody in who asks. */
let knowsTheSecret: boolean;

beforeEach(() => {
	asked = [];
	knowsTheSecret = true;
	globalThis.fetch = (async (input: Request | string | URL) => {
		const url = new URL(input instanceof Request ? input.url : String(input));
		asked.push(url.href);
		const capabilities = servers[url.origin];
		if (!capabilities) throw new TypeError("Failed to fetch");
		if (url.pathname.endsWith("/registration-status"))
			return knowsTheSecret
				? Response.json({ allowPublicSignup: false })
				: Response.json(
						{ type: "x", title: "x", status: 403, code: "SERVER_CLOSED" },
						{ status: 403 },
					);
		return Response.json({
			serverRelease: "0.5.2",
			api: { supportedMajors: [1], preferredMajor: 1 },
			limits: {
				itemCiphertextBytes: "1048576",
				encryptedVaultKeyBytes: "2048",
				bulkImportBytes: "16777216",
				bulkImportItems: 200,
			},
			capabilities,
		});
	}) as typeof fetch;
});
afterEach(() => {
	cleanup();
	globalThis.fetch = originalFetch;
});

function SignIn() {
	const { url, insecureTransportConfirmed, askAgain } = useAccountServer();
	return (
		<>
			<p>
				Signing in at {url}
				{insecureTransportConfirmed && " without HTTPS"}
			</p>
			{askAgain && (
				<button type="button" onClick={askAgain}>
					Other address
				</button>
			)}
		</>
	);
}

const show = (url: string | null) => {
	const fake = createFakeRuntimeTransport();
	const client = createRuntimeClient({ transport: fake });
	render(
		<I18nProvider>
			<RuntimeProvider client={client}>
				<AccountServerProvider url={url} platform="desktop">
					<SignIn />
				</AccountServerProvider>
			</RuntimeProvider>
		</I18nProvider>,
	);
	return fake;
};
const address = () => screen.getByLabelText<HTMLInputElement>("Address");
const enter = (text: string) => {
	fireEvent.change(address(), { target: { value: text } });
	fireEvent.click(screen.getByRole("button", { name: "Continue" }));
};

test("a page that came from its Server asks for no address", () => {
	show("https://bittery.example");
	expect(
		screen.getByText("Signing in at https://bittery.example"),
	).toBeTruthy();
	expect(asked).toEqual([]);
});

test("a kit names the address that the person uses, with the secret of the Server", async () => {
	globalThis.fetch = (async () =>
		Response.json({
			address: "https://official.example/open#k7qm-x2pd-9rtw-h4vz-c3nb",
			shareLinksOpen: true,
		})) as unknown as typeof fetch;
	function Kit() {
		const { wholeAddress } = useAccountServer();
		const [address, setAddress] = useState("");
		return (
			<button
				type="button"
				onClick={() => void wholeAddress().then(setAddress)}
			>
				Kit {address}
			</button>
		);
	}
	render(
		<I18nProvider>
			<AccountServerProvider url="https://bittery.example" platform="web">
				<Kit />
			</AccountServerProvider>
		</I18nProvider>,
	);
	fireEvent.click(screen.getByRole("button"));
	await screen.findByText(
		"Kit https://bittery.example/open#k7qm-x2pd-9rtw-h4vz-c3nb",
	);
});

test("an Account that uses plain HTTP is not asked again, and leads to another Server", () => {
	const toAnother = mock(() => {});
	render(
		<I18nProvider>
			<AccountServerProvider
				url="http://nas.example"
				isAllowed
				onAskAgain={toAnother}
				platform="desktop"
			>
				<SignIn />
			</AccountServerProvider>
		</I18nProvider>,
	);
	screen.getByText("Signing in at http://nas.example without HTTPS");
	fireEvent.click(screen.getByRole("button", { name: "Other address" }));
	expect(toAnother).toHaveBeenCalledTimes(1);
	expect(asked).toEqual([]);
});

test("Desktop asks where the Server is and goes on once one answers", async () => {
	servers = { "https://bittery.example": [] };
	show(null);
	enter("bittery.exmaple");
	expect(await screen.findByRole("alert")).toHaveProperty(
		"textContent",
		"No Bittery answers there. Is the address right?",
	);
	enter("bittery.example");
	await screen.findByText("Signing in at https://bittery.example");

	// The way back keeps what was written.
	fireEvent.click(screen.getByRole("button", { name: "Other address" }));
	expect(address().value).toBe("bittery.example");
});

test("nothing is sent over plain HTTP to another computer before somebody allows it", async () => {
	servers = { "http://nas.example": ["insecure-http"] };
	show(null);
	fireEvent.change(address(), { target: { value: "http://nas.example" } });
	const next = screen.getByRole<HTMLButtonElement>("button", {
		name: "Continue",
	});
	expect(next.disabled).toBe(true);
	expect(asked).toEqual([]);

	fireEvent.click(screen.getByRole("switch"));
	await waitFor(() => expect(next.disabled).toBe(false));
	fireEvent.click(next);
	await screen.findByText("Signing in at http://nas.example without HTTPS");
});

test("a Server that only takes encrypted connections says so", async () => {
	servers = { "http://nas.example": [] };
	show(null);
	fireEvent.change(address(), { target: { value: "http://nas.example" } });
	fireEvent.click(screen.getByRole("switch"));
	fireEvent.click(screen.getByRole("button", { name: "Continue" }));
	expect((await screen.findByRole("alert")).textContent).toStartWith(
		"This server only accepts encrypted connections.",
	);
});

test("a closed Server says which part of the address is missing", async () => {
	servers = { "https://bittery.example": [] };
	knowsTheSecret = false;
	show(null);
	for (const [text, said] of [
		[
			"bittery.example",
			"The part after the # is missing. Paste the whole address.",
		],
		[
			"bittery.example/open#k7qm-x2pd",
			"The part after the # is not complete. It has 20 characters.",
		],
		[
			"bittery.example/open#k7qm-x2pd-9rtw-h4vz-c3nb",
			"This address does not open the server. There may be a new one by now.",
		],
	] as const) {
		enter(text);
		await waitFor(() =>
			expect(screen.getByRole("alert").textContent).toBe(said),
		);
	}
	knowsTheSecret = true;
	enter("bittery.example/open#k7qm-x2pd-9rtw-h4vz-c3nb");
	await screen.findByText(
		"Signing in at https://bittery.example/open#k7qm-x2pd-9rtw-h4vz-c3nb",
	);
	expect(asked.every((url) => !url.includes("k7qm"))).toBe(true);
});

test("a replacement code needs confirmation before Desktop tries its key", async () => {
	const fake = show(null);
	const link = `https://home.test/open#k7qm-x2pd-9rtw-h4vz-c3nb?pin=${"ab".repeat(32)}`;
	fake.answer({
		type: "succeeded",
		value: { type: "serverSearched", answer: { type: "keyChanged" } },
	});
	enter(link);
	const confirm = await screen.findByRole("switch");
	const next = screen.getByRole<HTMLButtonElement>("button", {
		name: "Continue",
	});
	expect(next.disabled).toBe(true);
	expect(asked).toEqual([]);
	fireEvent.click(confirm);
	fireEvent.click(next);
	await waitFor(() =>
		expect(fake.pendingRequests()[0]?.request).toEqual({
			type: "confirmServerKey",
			address: link,
		}),
	);
	fake.answer({
		type: "succeeded",
		value: {
			type: "serverSearched",
			answer: { type: "found", serverUrl: link, sendsMail: false },
		},
	});
	await screen.findByText(`Signing in at ${link}`);
	expect(asked).toEqual([]);
});
