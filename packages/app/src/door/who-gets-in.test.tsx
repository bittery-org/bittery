import { afterEach, expect, mock, test } from "bun:test";
import type { ApiClient } from "@bittery/api-contract";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { PlatformProvider } from "../platform";

const https = "https://bittery.example/open#k7qm-x2pd-9rtw-h4vz-c3nb";
let address = https;
const { toast } = await import("@bittery/ui");
const runtime = await import("@bittery/client-runtime/react");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	...runtime,
	useRuntimeSession: () => ({
		state: "unlocked",
		waitingReason: "serverKeyMismatch",
	}),
	useRuntimeServerAddress: () => ({
		status: "ready",
		data: {
			address,
			shareLinksOpen: true,
		},
	}),
	useRuntimeSetShareLinksOpen: () => ({ isPending: false, mutate: () => {} }),
}));
const { NewAddressNotice } = await import("./new-address-notice");
const { WhoGetsIn } = await import("./who-gets-in");
const { AnotherDevice } = await import("./another-device");

afterEach(() => {
	cleanup();
	address = https;
});

test("the Server in Desktop offers no address or code for other devices", () => {
	render(
		<I18nProvider>
			<QueryClientProvider client={new QueryClient()}>
				<PlatformProvider
					platform={{
						serverUrl: "http://127.0.0.1:0",
						publicApi: () => ({}) as ApiClient,
						openFile: async () => {},
						onLogOut: () => {},
					}}
				>
					<WhoGetsIn />
					<AnotherDevice />
				</PlatformProvider>
			</QueryClientProvider>
		</I18nProvider>,
	);
	expect(screen.queryByTestId("who-gets-in")).toBeNull();
	expect(screen.queryByTestId("another-device")).toBeNull();
});

function showAdmin(serverUrl: string, usesDesktopServer = false) {
	render(
		<I18nProvider>
			<QueryClientProvider client={new QueryClient()}>
				<PlatformProvider
					platform={{
						serverUrl,
						usesDesktopServer,
						publicApi: () => ({}) as ApiClient,
						knock: async () => "closed",
						openFile: async () => {},
						onLogOut: () => {},
					}}
				>
					<WhoGetsIn />
				</PlatformProvider>
			</QueryClientProvider>
		</I18nProvider>,
	);
}

test("the pairing code is visible only while the administrator reveals the address", async () => {
	showAdmin("https://bittery.example");
	expect(screen.queryByTestId("address-code")).toBeNull();
	fireEvent.click(screen.getByRole("button", { name: "Show the secret part" }));
	expect(await screen.findByTestId("address-code")).toBeTruthy();
	fireEvent.click(screen.getByRole("button", { name: "Hide the secret part" }));
	expect(screen.queryByTestId("address-code")).toBeNull();
});

test("an administrator hears when the Server is set up with another address", () => {
	const show = (serverUrl: string) => {
		showAdmin(serverUrl);
		const note = screen.queryByTestId("other-address")?.textContent;
		cleanup();
		return note;
	};
	expect(show("https://bittery.example")).toBeUndefined();
	expect(show("https://nas.example")).toContain("https://nas.example");
});

test("the address explains what protects the connection to the advertised Server", () => {
	for (const [link, explanation] of [
		[https, "normal certificate checks"],
		[`${https}?pin=${"cd".repeat(32)}`, "check the server key"],
		[https.replace("https:", "http:"), "HTTP does not encrypt"],
	] as const) {
		address = link;
		showAdmin("https://bittery.example");
		expect(screen.getByTestId("who-gets-in").textContent).toContain(
			explanation,
		);
		cleanup();
	}
});

test("paired administrators cannot enable public sharing on the private listener", () => {
	showAdmin("https://192.168.10.8:48220", true);
	expect(screen.queryByTestId("door-links")).toBeNull();
});

test("a key warning offers both same-key routes and a fresh verified sign-in", () => {
	const repair = mock(() => {});
	const signIn = mock(() => {});
	render(
		<I18nProvider>
			<PlatformProvider
				platform={{
					serverUrl: "https://container.test",
					publicApi: () => ({}) as ApiClient,
					openFile: async () => {},
					onLogOut: () => {},
					onRepairAddress: repair,
					onNewAddress: signIn,
				}}
			>
				<NewAddressNotice />
			</PlatformProvider>
		</I18nProvider>,
	);
	fireEvent.click(screen.getByRole("button", { name: "Server addresses" }));
	expect(repair).toHaveBeenCalledTimes(1);
	expect(signIn).toHaveBeenCalledTimes(0);
	fireEvent.click(
		screen.getByRole("button", { name: "Verify a replacement key" }),
	);
	expect(signIn).toHaveBeenCalledTimes(1);
});
