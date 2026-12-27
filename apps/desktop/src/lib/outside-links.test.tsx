import { afterEach, expect, mock, test } from "bun:test";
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
import type {
	OutsideLinks,
	SetOutsideLinksArgs,
} from "../generated/tauri-commands";

let serverUrl = "http://127.0.0.1:0";
let setting: OutsideLinks;
const set = mock(async ({ url }: SetOutsideLinksArgs) => {
	if (url && !url.startsWith("https://")) throw new Error("invalid");
	setting = { url, listening: url !== null };
});
const read = mock(async () => setting);
mock.module("./native", () => ({ outsideLinks: read, setOutsideLinks: set }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeAccountIdentity: () => ({ serverUrl }),
	useRuntimeSession: () => ({ accountId: "alice" }),
}));
mock.module("@bittery/app", () => ({
	isLocalServer: (url: string) => url === "http://127.0.0.1:0",
	SettingRow: ({
		state,
		children,
	}: {
		state: ReactNode;
		children: ReactNode;
	}) => (
		<>
			<h2>{state}</h2>
			{children}
		</>
	),
	SettingText: ({ children }: { children: ReactNode }) => <p>{children}</p>,
	SettingForm: ({ children }: { children: ReactNode }) => <div>{children}</div>,
}));
const { OutsideLinksSetting } = await import("./outside-links");

afterEach(() => {
	cleanup();
	set.mockClear();
	read.mockClear();
});
function show(local = true) {
	serverUrl = local ? "http://127.0.0.1:0" : "https://vault.example";
	setting = { url: null, listening: false };
	render(
		<I18nProvider>
			<QueryClientProvider client={new QueryClient()}>
				<OutsideLinksSetting />
			</QueryClientProvider>
		</I18nProvider>,
	);
}

test("a remote account cannot publish the server on this computer", () => {
	show(false);
	expect(read).not.toHaveBeenCalled();
	expect(screen.queryByRole("heading")).toBeNull();
});

test("only explicit opt-in enables the share listener and a failed save stays off", async () => {
	show();
	const toggle = await screen.findByRole("switch");
	expect(toggle.getAttribute("aria-checked")).toBe("false");
	expect(document.body.textContent).toContain("127.0.0.1:3031");
	expect(document.body.textContent).toContain("no relay");
	expect(document.body.textContent).toContain("mail server");
	expect(document.body.textContent).toContain("awake");
	const type = (value: string) =>
		fireEvent.change(screen.getByRole("textbox"), { target: { value } });
	type("http://share.example");
	expect(set).not.toHaveBeenCalled();
	fireEvent.click(toggle);
	expect(set).not.toHaveBeenCalled();
	const password = () =>
		screen.getByLabelText("Master password") as HTMLInputElement;
	fireEvent.change(password(), { target: { value: "test proof" } });
	fireEvent.click(toggle);
	await screen.findByRole("alert");
	expect(password().value).toBe("");
	expect(toggle.getAttribute("aria-checked")).toBe("false");
	type("https://share.example");
	fireEvent.change(password(), { target: { value: "test proof" } });
	fireEvent.click(toggle);
	expect(set).toHaveBeenLastCalledWith({
		url: "https://share.example",
		accountId: "alice",
		masterPassword: "test proof",
	});
	await screen.findByText("On · https://share.example");
	expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
	fireEvent.click(screen.getByRole("switch"));
	await waitFor(() =>
		expect(set).toHaveBeenLastCalledWith({
			url: null,
			masterPassword: null,
			accountId: "alice",
		}),
	);
	await waitFor(() =>
		expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe(
			"false",
		),
	);
});
