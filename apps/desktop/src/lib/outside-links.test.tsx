import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	act,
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

const { useAttempt } = await import("@bittery/app");
let serverUrl = "http://127.0.0.1:0";
let setting: OutsideLinks;
const set = mock(async ({ url }: SetOutsideLinksArgs) => {
	if (url && !url.startsWith("https://")) throw new Error("invalid");
	setting = { url, listening: url !== null };
});
const read = mock(async (): Promise<OutsideLinks | null> => setting);
mock.module("./native", () => ({ outsideLinks: read, setOutsideLinks: set }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeAccountIdentity: () => ({ serverUrl }),
	useRuntimeSession: () => ({ accountId: "alice" }),
}));
mock.module("@bittery/app", () => ({
	useAttempt,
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
function show(
	local = true,
	initial: OutsideLinks = { url: null, listening: false },
) {
	serverUrl = local ? "http://127.0.0.1:0" : "https://vault.example";
	setting = initial;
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
	await screen.findByRole("heading", { name: "On · https://share.example" });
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

test("a failed withdrawal reports the closed listener and lets the person retry removal", async () => {
	show(true, { url: "https://share.example", listening: true });
	// A listener can close even if its saved address could not be removed.
	set.mockImplementationOnce(async () => {
		setting = { ...setting, listening: false };
		throw "not-saved";
	});
	const toggle = await screen.findByRole("switch");
	await act(async () => {
		fireEvent.click(toggle);
	});
	const retry = await screen.findByRole("button", {
		name: "Remove saved address",
	});
	expect(screen.getByRole("alert").textContent).toContain(
		"Links are off for now",
	);
	expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("false");
	await act(async () => {
		fireEvent.click(retry);
	});
	await screen.findByRole("heading", {
		name: "Off · Set up an HTTPS address to create links",
	});
});

test("an unreadable approval warns about restart and can be removed without the address", async () => {
	read.mockResolvedValueOnce(null);
	show();
	await screen.findByRole("heading", { name: "Off · Check the saved address" });
	expect(screen.getByRole("alert").textContent).toContain("restart");
	fireEvent.click(screen.getByRole("button", { name: "Remove saved address" }));
	await screen.findByRole("heading", {
		name: "Off · Set up an HTTPS address to create links",
	});
	expect(set).toHaveBeenCalledWith({
		url: null,
		masterPassword: null,
		accountId: "alice",
	});
});
