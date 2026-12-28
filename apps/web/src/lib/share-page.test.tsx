import { afterEach, expect, mock, test } from "bun:test";
import { ApiError } from "@bittery/api-contract";
import { cleanup, fireEvent, openAccounts, screen } from "@bittery/app/testing";
import type { ComponentType } from "react";

Object.assign(globalThis, {
	Event: window.Event,
	CustomEvent: window.CustomEvent,
	NodeFilter: (window as unknown as { NodeFilter: unknown }).NodeFilter,
});

let link = { valid: true, accessMode: "email-restricted", reason: "" };
const refuse = async () => {
	throw new ApiError({ status: 400 } as never, null);
};
let disabled = false;
const api = {
	share: {
		public: async () => {
			if (disabled)
				throw new ApiError(
					{
						code: "SERVER_CLOSED",
						type: "about:blank",
						title: "Forbidden",
						status: 403,
					},
					null,
				);
			return { data: link };
		},
		verifyEmail: refuse,
		emailAccess: refuse,
	},
};
const real = await import("@tanstack/react-router");
mock.module("@tanstack/react-router", () => ({
	...real,
	createFileRoute: () => (options: object) => ({
		...options,
		useParams: () => ({ token: "token" }),
	}),
}));
mock.module("@bittery/app", () => ({ useServerSendsMail: () => true }));
mock.module("@/lib/auth-server", () => ({
	getServerUrl: () => "https://bittery.test",
}));
mock.module("@/lib/share-link", () => ({
	shareLinkApi: () => api,
	readShareKey: () => "key",
	loadShareOpener: async () => () => ({}),
}));
const { Route } = (await import("../routes/share.$token")) as unknown as {
	Route: { component: ComponentType };
};
afterEach(cleanup);

/** Somebody asks for a code and hears no. Then stands there what the Server says about the link by now. */
async function askForCode(now: Partial<typeof link>, word: string) {
	link = { valid: true, accessMode: "email-restricted", reason: "" };
	const { render, settled } = await openAccounts();
	const until = async (isSo: () => unknown) => {
		for (let turn = 0; turn < 50 && !isSo(); turn += 1) {
			await Bun.sleep(1);
			await settled();
		}
	};
	render(<Route.component />);
	await until(() => screen.queryByRole("textbox"));
	fireEvent.change(screen.getByRole("textbox"), {
		target: { value: "ada@example.test" },
	});
	link = { ...link, ...now };
	fireEvent.submit(document.querySelector("form") as HTMLFormElement);
	await until(() => document.body.textContent?.includes(word));
	expect(document.body.textContent).toContain(word);
}

test("whoever asks for a code of a link that was taken back hears that, and not to check the address", async () => {
	await askForCode(
		{ valid: false, reason: "revoked" },
		"This link was revoked",
	);
	cleanup();
	await askForCode({}, "Check the address and the code");
});

test("an administrator turning off links is not a connection failure", async () => {
	const { render } = await openAccounts();
	disabled = true;
	try {
		render(<Route.component />);
		await screen.findByText("Share links are turned off");
		expect(document.body.textContent).toContain("Ask the sender");
		expect(document.body.textContent).not.toContain("No connection");
		expect(screen.queryByRole("button", { name: /try again/i })).toBeNull();
	} finally {
		disabled = false;
	}
});
