import { afterEach, expect, mock, test } from "bun:test";
import { AppProviders, createQueryClient, setHostSaveFile } from "@bittery/app";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type { AccountStatus } from "@bittery/client-runtime/protocol";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { onlineManager } from "@tanstack/react-query";
import {
	createMemoryHistory,
	createRouter,
	RouterProvider,
} from "@tanstack/react-router";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import type { AskServerArgs } from "../generated/tauri-commands";

globalThis.scrollTo = () => {};

const LOCAL = "http://127.0.0.1:0";
const ADDRESS = `${LOCAL}/open#k7qm-x2pd-9rtw-h4vz-c3nb`;
const start = mock(async () => ADDRESS);
const restore = mock(async (_input: { moving: boolean }) => ADDRESS);
const abandon = mock(async () => {});
const takeLink = mock(
	async (): Promise<{ address: string; host: string } | null> => null,
);
let allowPublicSignup = true;
const ask = mock(async ({ path }: AskServerArgs) => ({
	status: 200,
	contentType: "application/json",
	body: JSON.stringify(
		path === "/api/meta"
			? {
					serverRelease: "0.6.0",
					api: { supportedMajors: [1], preferredMajor: 1 },
					limits: {
						itemCiphertextBytes: "1048576",
						encryptedVaultKeyBytes: "2048",
						bulkImportBytes: "16777216",
						bulkImportItems: 200,
					},
					capabilities: [],
				}
			: { allowPublicSignup },
	),
}));
const native = await import("./native");
mock.module("./native", () => ({
	...native,
	askServer: ask,
	startLocalServer: start,
	restoreBackup: restore,
	abandonLocalSetup: abandon,
	takeServerLink: takeLink,
	listenServerLink: async () => () => {},
}));
const { routeTree } = await import("../routeTree.gen");
const { Route: app } = await import("../routes/_app");
app.update({ component: () => <p>Vaults opened</p> });

afterEach(() => {
	cleanup();
	setHostSaveFile(null);
	onlineManager.setOnline(true);
	allowPublicSignup = true;
	start.mockClear();
	restore.mockClear();
	ask.mockClear();
	abandon.mockClear();
});

const account = {
	accountId: "mine",
	access: "unlocked",
	replicaRevision: "1",
	displayIdentity: {
		serverUrl: LOCAL,
		email: "ada@example.test",
		name: "Ada",
		secretKeyHint: "A3-7QKM2P",
		teamName: null,
		teamAvatarUrl: null,
	},
} satisfies AccountStatus;

/** Use the Desktop routes and bridge for public questions, and let Core report a successful signup. */
async function open({
	at = "/",
	accounts = [] as AccountStatus[],
	enrolled = true,
} = {}) {
	const transport = createFakeRuntimeTransport();
	const runtimeClient = createRuntimeClient({ transport });
	runtimeClient.session().subscribe(() => {});
	await transport.settled();
	let revision = 0;
	const show = (accounts: AccountStatus[]) =>
		transport.publish({
			type: "runtimeStatus",
			value: {
				accountId: null,
				closed: false,
				revision: String(++revision),
				accounts,
			},
		});
	show(accounts);
	const writeKit = mock(async (_kit: unknown) => "bittery:emergency-kit?v=1");
	const complete = mock(
		async (_signup: unknown): Promise<{ accountId: string | null }> => {
			show([account]);
			return { accountId: "mine" };
		},
	);
	const enable = mock(async (_id: string, _on: boolean) => true);
	const recover = mock(async (_request: unknown) => false);
	Object.assign(runtimeClient, {
		setLanguage: async () => {},
		prepareSignup: async () => ({
			secretKey: "A3-7QKM2P-2XHT4D-R6WVB-3NYCF-7JGLZ",
			recoveryKey: "R1-4TNQ2K-X2VDMH-7PWGC-L2RZF-3BYKJ-6HSTV-Q7MXD",
		}),
		writeEmergencyKit: writeKit,
		discardAccountSetup: async () => {},
		completeSignup: complete,
		sendRecoveryCode: recover,
		biometricAvailability: async () => ({
			hardware: { kind: "touchId", hasHardware: true, isEnrolled: enrolled },
			accounts: [{ accountId: "mine", enabled: false }],
		}),
		setBiometricEnabled: enable,
	});
	setHostSaveFile(async () => true);
	const queryClient = createQueryClient();
	const history = createMemoryHistory({ initialEntries: [at] });
	const router = createRouter({
		routeTree,
		history,
		context: { queryClient, runtimeClient },
	});
	await router.load();
	await act(async () => {
		render(
			<AppProviders queryClient={queryClient} runtimeClient={runtimeClient}>
				<RouterProvider router={router} />
			</AppProviders>,
		);
	});
	return { history, writeKit, complete, enable, recover };
}

const click = async (name: string) => {
	const button = await screen.findByRole("button", { name });
	await act(async () => {
		fireEvent.click(button);
	});
};
const write = async (label: string, value: string) =>
	fireEvent.input(await screen.findByLabelText(label), { target: { value } });

async function signUp() {
	expect(start).not.toHaveBeenCalled();
	await click("On this computer");
	await write("Name", " Ada ");
	await write("Email", "Ada@Example.Test");
	await click("Continue");
	await write("Master password", "only known to me");
	await click("Continue");
	await click("Download");
	await click("Later");
}

test("the local account needs a valid email address just like any other account", async () => {
	await open();
	await click("On this computer");
	await write("Name", "Ada");
	for (const email of ["", "incomplete"]) {
		await write("Email", email);
		await click("Continue");
		await screen.findByText("That is not an email address yet.");
		expect(screen.queryByLabelText("Master password")).toBeNull();
	}
});

test("on this computer, signup and the kit use the entered email even offline", async () => {
	onlineManager.setOnline(false);
	const { history, complete, enable, writeKit } = await open();
	await signUp();
	await screen.findByRole("button", { name: "Unlock with Touch ID" });
	expect(start).toHaveBeenCalledTimes(1);
	expect(ask.mock.calls[0]?.[0]).toMatchObject({
		serverUrl: ADDRESS,
		path: "/api/v1/auth/registration-status",
	});
	const login = { serverUrl: ADDRESS, email: "ada@example.test" };
	expect(writeKit.mock.calls[0]?.[0]).toMatchObject(login);
	expect(complete.mock.calls[0]?.[0]).toMatchObject({
		...login,
		name: "Ada",
		masterPassword: "only known to me",
		insecureTransportConfirmed: false,
	});
	expect(history.location.href).toBe("/signup");
	expect(JSON.stringify(localStorage)).not.toContain("k7qm");
	expect(enable).not.toHaveBeenCalled();
	await click("Unlock with Touch ID");
	await screen.findByText("Vaults opened");
	expect(enable.mock.calls).toEqual([["mine", true]]);
});

test("biometric unlock may be declined, and is skipped when not set up", async () => {
	for (const enrolled of [true, false]) {
		const { enable } = await open({ enrolled });
		await signUp();
		if (enrolled) {
			await screen.findByRole("button", { name: "Unlock with Touch ID" });
			await click("Later");
		}
		await screen.findByText("Vaults opened");
		expect(enable).not.toHaveBeenCalled();
		cleanup();
		start.mockClear();
	}
});

test("a failed start can be retried, and the same choice opens an existing local account", async () => {
	start.mockRejectedValueOnce(new Error("private diagnostic"));
	allowPublicSignup = false;
	await open();
	await click("On this computer");
	expect((await screen.findByRole("alert")).textContent).not.toContain(
		"private diagnostic",
	);
	await click("On this computer");
	expect((await screen.findByLabelText<HTMLInputElement>("Email")).value).toBe(
		"",
	);
});

test("if the Server created the Account but Desktop could not open it, sign in with the saved kit", async () => {
	const { complete } = await open();
	complete.mockImplementationOnce(async () => {
		allowPublicSignup = false;
		return { accountId: null };
	});
	await signUp();
	expect((await screen.findByLabelText<HTMLInputElement>("Email")).value).toBe(
		"",
	);
});

test("offline recovery uses the person's email and goes straight to the Recovery Key", async () => {
	onlineManager.setOnline(false);
	allowPublicSignup = false;
	const { recover } = await open({ at: "/recover" });
	await click("On this computer");
	expect((await screen.findByLabelText<HTMLInputElement>("Email")).value).toBe(
		"",
	);
	await write("Email", "Other@Example.Test");
	await click("Continue");
	await screen.findByText("Your Recovery Key");
	expect(recover.mock.calls[0]?.[0]).toMatchObject({
		serverUrl: ADDRESS,
		email: "other@example.test",
	});
});

test("an existing Server still asks for its address, including on loopback", async () => {
	allowPublicSignup = false;
	await open();
	await click("I have an address");
	await click("Back");
	await click("I have an address");
	await write("Address", "http://127.0.0.1:4000");
	await click("Continue");
	expect((await screen.findByLabelText<HTMLInputElement>("Email")).value).toBe(
		"",
	);
	expect(start).not.toHaveBeenCalled();
});

test("adding an Account goes straight to the address", async () => {
	await open({ at: "/login?isAdding=true", accounts: [account] });
	expect(
		(await screen.findByLabelText<HTMLInputElement>("Address")).value,
	).toBe("");
	expect(screen.queryByText("On this computer")).toBeNull();
	expect(start).not.toHaveBeenCalled();
});

test("adding to a remote profile offers a local account, and Back abandons setup", async () => {
	const remote = {
		...account,
		displayIdentity: {
			...account.displayIdentity,
			serverUrl: "https://home.example.test",
		},
	};
	await open({ at: "/login?isAdding=true", accounts: [remote] });
	await click("On this computer");
	await screen.findByLabelText("Email");
	await click("Back");
	await click("I have an address");
	await screen.findByLabelText("Address");
	expect(abandon).toHaveBeenCalledTimes(1);
});

test("a known remote Account bypasses setup and keeps its Server", async () => {
	allowPublicSignup = false;
	const serverUrl = "https://home.example.test";
	await open({
		accounts: [
			{
				...account,
				access: "signedOut",
				displayIdentity: {
					...account.displayIdentity,
					serverUrl,
					email: "ada@example.test",
				},
			},
		],
	});
	await screen.findByLabelText("Email");
	expect(ask.mock.calls[0]?.[0].serverUrl).toBe(serverUrl);
	expect(start).not.toHaveBeenCalled();
});

test("only native code asks for the paper key and a move requires an explicit choice", async () => {
	allowPublicSignup = false;
	restore.mockRejectedValueOnce(new Error("private diagnostic"));
	const { history } = await open();
	await click("Restore a Server backup");
	expect(screen.queryByLabelText("Backup key")).toBeNull();
	await click("Choose backup file");
	expect(restore).toHaveBeenCalledWith({ moving: false });
	expect(screen.queryByLabelText("Backup key")).toBeNull();
	expect(screen.queryByText("private diagnostic")).toBeNull();
	expect((await screen.findByRole("alert")).textContent).toContain(
		"Retry to resume",
	);
	expect(start).not.toHaveBeenCalled();
	fireEvent.click(
		screen.getByRole("switch", {
			name: "Planned move from a trusted computer",
		}),
	);

	await click("Choose backup file");
	expect(restore).toHaveBeenCalledWith({ moving: true });
	await screen.findByLabelText("Email");
	expect(start).not.toHaveBeenCalled();
	expect(history.location.href).not.toContain("paper");
	expect(JSON.stringify(localStorage)).not.toContain("paper copy");
});

test("a link still needs confirmation before its address appears", async () => {
	const address = "https://home.example.test/open#k7qm-x2pd-9rtw-h4vz-c3nb";
	takeLink.mockResolvedValueOnce({ address, host: "home.example.test" });
	await open();
	await screen.findByRole("dialog", { name: "home.example.test" });
	expect(screen.queryByLabelText("Address")).toBeNull();
	await click("Connect");
	const input = await screen.findByLabelText<HTMLInputElement>("Address");
	expect(input.value).toBe(address);
	expect(input.type).toBe("password");
	fireEvent.change(input, { target: { value: "https://home.example.test" } });
	expect(input.type).toBe("text");
	expect(start).not.toHaveBeenCalled();
	expect(ask).not.toHaveBeenCalled();
});
