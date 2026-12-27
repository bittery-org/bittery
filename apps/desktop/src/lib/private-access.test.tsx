import { afterEach, expect, mock, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";
import type { ReactNode } from "react";
import type { StartPrivateAccessArgs } from "../generated/tauri-commands";

const local = "http://127.0.0.1:0";
const origin = "https://192.168.1.20:48220";
let serverUrl = local;
let on = false;
let routes: string[] | null = [];
const start = mock(async ({ networkId }: StartPrivateAccessArgs) => {
	on = networkId === "this connection";
});
const stop = mock(async () => {
	on = false;
});
const change = mock(
	async ({
		address,
		remove,
	}: Parameters<RuntimeClient["changeServerRoute"]>[0]) => {
		routes = remove ? [] : [address];
	},
);
mock.module("./native", () => ({
	privateAccessStatus: async () => ({
		networks: [{ origin, name: "Wi-Fi", id: "this connection" }],
		addresses: on ? [`${origin}/open#fixture`] : [],
	}),
	startPrivateAccess: start,
	stopPrivateAccess: stop,
}));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeAccountIdentity: () => ({ serverUrl }),
	useRuntimeSession: () => ({ accountId: "account" }),
	useRuntimeClient: () => ({
		readServerRoutes: async () => routes,
		changeServerRoute: change,
	}),
}));
mock.module("@bittery/app", () => ({
	isLocalServer: (address: string) => address === local,
	SettingRow: ({ children }: { children: ReactNode }) => (
		<section>{children}</section>
	),
	SettingText: ({ children }: { children: ReactNode }) => <p>{children}</p>,
	AddressCode: () => <span data-testid="qr" />,
	AddressToCopy: () => <span data-testid="link" />,
}));

const { PrivateAccessSetting } = await import("./private-access");
function show() {
	render(
		<I18nProvider>
			<QueryClientProvider client={new QueryClient()}>
				<PrivateAccessSetting />
			</QueryClientProvider>
		</I18nProvider>,
	);
}
afterEach(() => {
	cleanup();
	serverUrl = local;
	routes = [];
	on = false;
	start.mockClear();
	stop.mockClear();
	change.mockClear();
});

test("no listener or pairing code before a network choice and a separate switch", async () => {
	show();
	const network = await screen.findByRole("radio");
	expect(screen.getByText(/firewall/i)).toBeTruthy();
	expect(screen.queryByTestId("qr") === null).toBe(true);
	fireEvent.click(network);
	expect(start).not.toHaveBeenCalled();
	fireEvent.click(screen.getByRole("switch"));
	expect(await screen.findByTestId("qr")).toBeTruthy();
	expect(start.mock.calls).toEqual([[{ networkId: "this connection" }]]);
	expect(screen.getByText(/Secret Key from your Emergency Kit/i)).toBeTruthy();
	expect(screen.getByTestId("link")).toBeTruthy();
	fireEvent.click(screen.getByRole("switch"));
	await waitFor(() => expect(screen.queryByTestId("qr") === null).toBe(true));
	expect(stop).toHaveBeenCalledTimes(1);
});

test("an existing Account sends only a route change to Core and starts no second Server", async () => {
	serverUrl = origin;
	show();
	const address = "https://10.12.3.4:48220";
	fireEvent.change(await screen.findByRole("textbox"), {
		target: { value: address },
	});
	fireEvent.click(screen.getByText("Verify and add"));
	expect(await screen.findByText(address)).toBeTruthy();
	fireEvent.click(screen.getByText("Remove address"));
	await waitFor(() => expect(screen.queryByText(address) === null).toBe(true));
	expect(change.mock.calls).toEqual([
		[{ accountId: "account", address, remove: false }],
		[{ accountId: "account", address, remove: true }],
	]);
	expect(start).not.toHaveBeenCalled();
});
