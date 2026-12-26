import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { m } from "@bittery/i18n/paraglide/messages";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/react";
import { type ReactNode, useState, useSyncExternalStore } from "react";

// A question dispatches events and walks the focusable nodes of jsdom's document.
globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;
globalThis.NodeFilter = window.NodeFilter;

const EMAIL = "lena@brandt.example";
const NEW_EMAIL = "lena@neu.example";
const PASSWORD = "am Seeblick steht ein Boot";
const kit = {
	serverUrl: "https://bittery.brandt.example",
	email: EMAIL,
	secretKey: "A3-7QKM2P-2XHT4D-R6WVB-3NYCF-7JGLZ",
	recoveryKey: "R1-4TNQ2K-X2VDMH-7PWGC-L2RZF-3BYKJ-6HSTV-Q7MXD",
};

const calls: string[] = [];
const fails =
	(
		code:
			| "CREDENTIALS_REJECTED"
			| "MASTER_PASSWORD_UNCHANGED"
			| "OUTCOME_UNKNOWN",
	) =>
	() => {
		throw new RuntimeRequestError(code, "refused");
	};
const made = () => ({ type: "credentialsChanged", unlocked: true });
let change: (code?: string | null) => unknown;
let deletion: () => unknown;
let removal: () => unknown;
let sendsMail: boolean;
let isSaved: boolean;
let isKitMade: boolean;

function onlyWithPassword(typed: string) {
	if (typed !== PASSWORD) fails("CREDENTIALS_REJECTED")();
}
const client = {
	prepareEmergencyKit: async (input: { currentMasterPassword: string }) => {
		if (!isKitMade) fails("OUTCOME_UNKNOWN")();
		onlyWithPassword(input.currentMasterPassword);
		calls.push("new key");
		return kit;
	},
	writeEmergencyKit: async () => "bittery:emergency-kit?…",
	checkEmergencyKit: async (input: { lastCharacters: string }) =>
		kit.secretKey.endsWith(input.lastCharacters),
	changeCredentials: async ({
		change: { type, code },
	}: {
		change: { type: string; code?: string | null };
	}) => {
		calls.push(code === undefined ? `change ${type}` : `change with ${code}`);
		return change(code);
	},
	prepareEmailChange: async (input: {
		currentMasterPassword: string;
		newEmail: string;
	}) => {
		onlyWithPassword(input.currentMasterPassword);
		calls.push(`code for ${input.newEmail}`);
		return sendsMail;
	},
	discardAccountSetup: async () => {
		calls.push("forget the key");
	},
	deleteAccount: async (input: { confirmEmail: string }) => {
		calls.push(`delete ${input.confirmEmail}`);
		return deletion();
	},
	removeAccount: async (accountId: string) => {
		calls.push(`remove ${accountId}`);
		return removal();
	},
	session: () => ({ getSnapshot: () => ({ accounts: [] }) }),
	selectAccount: (accountId: string | null) => {
		calls.push(`select ${accountId}`);
	},
};
let isTravelling = false;
let message = "";
const toast = Object.assign(
	(text: string) => {
		message = text;
	},
	{
		error: () => {},
		warning: (text: string) => {
			message = text;
		},
	},
);
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	DEVICE_SESSIONS_RESOURCE: "deviceSessions",
	useRuntimeClient: () => client,
	useRuntimeAccountIdentity: () => ({
		name: "Lena Brandt",
		email: EMAIL,
		serverUrl: kit.serverUrl,
		secretKeyHint: "A3-7QKM2P",
	}),
	useRuntimeCurrentUser: () => ({
		status: "ready",
		data: {
			role: "owner",
			hasRecoveryKey: true,
			passwordChangedAt: "2025-03-14T10:00:00Z",
			recoveryKeyCreatedAt: "2025-03-14T10:00:00Z",
		},
	}),
	useRuntimeDeviceSessions: () => ({ status: "ready", data: [] }),
	useRuntimeTravelMode: () => ({
		state: "ready",
		value: { isOn: isTravelling },
	}),
}));
mock.module("../items/items-provider", () => ({
	useItems: () => ({
		accountId: "account-1",
		items: [{ vaultId: "own" }, { vaultId: "own" }, { vaultId: "shared" }],
		trashedItems: [{ vaultId: "own" }, { vaultId: "shared" }],
		unreadable: [{ vaultId: "own" }],
		sortedVaults: [
			{ id: "own", name: "Private", members: [{}] },
			{ id: "shared", name: "Family", members: [{}, {}] },
		],
	}),
}));
mock.module("../kit/kit-file", () => ({
	downloadKit: async () => {
		if (!isSaved) throw new Error("no room");
		calls.push("file");
		return true;
	},
}));
const router = { history: { block: () => () => {} } };
const realRouter = await import("@tanstack/react-router");
mock.module("@tanstack/react-router", () => ({
	...realRouter,
	useRouter: () => router,
	useNavigate:
		() =>
		async ({ to }: { to: string }) => {
			calls.push(`go to ${to}`);
		},
}));

/** The address of the page. */
let openId: string | null = null;
const listeners = new Set<() => void>();
const goTo = (id: string | null) => {
	openId = id;
	for (const listener of listeners) listener();
};
mock.module("../frame/open-card", () => ({
	useOpenCard: () => ({
		openId: useSyncExternalStore(
			(listener) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
			() => openId,
		),
		open: goTo,
		close: () => goTo(null),
	}),
}));

const { LeavingProvider } = await import("../frame/leaving");
const { SettingsProvider } = await import("./settings-context");
const { PersonSetting } = await import("./person-setting");
const { KitSetting } = await import("./kit-setting");
const { DeleteSetting } = await import("./delete-setting");
const { PasswordSetting } = await import("./password-setting");

function Page({ children }: { children: ReactNode }) {
	const [queryClient] = useState(() => new QueryClient());
	return (
		<QueryClientProvider client={queryClient}>
			<I18nProvider>
				<LeavingProvider>
					<SettingsProvider>
						<ul>{children}</ul>
					</SettingsProvider>
				</LeavingProvider>
			</I18nProvider>
		</QueryClientProvider>
	);
}
const show = (id: string) => {
	render(
		<Page>
			<PersonSetting />
			<PasswordSetting />
			<KitSetting />
			<DeleteSetting />
		</Page>,
	);
	return turnTo(id);
};
const turnTo = (id: string | null) => act(async () => goTo(id));

beforeEach(() => {
	change = made;
	sendsMail = true;
	isSaved = true;
	isKitMade = true;
	isTravelling = false;
});
afterEach(async () => {
	cleanup();
	calls.length = 0;
	openId = null;
});

const press = (name: string, form?: string) =>
	act(async () => {
		const place = form ? within(screen.getByTestId(form)) : screen;
		fireEvent.click(place.getByRole("button", { name }));
	});
const write = (id: string, value: string) => {
	const input = document.getElementById(id);
	if (!input) throw new Error(`${id} is missing`);
	fireEvent.change(input, { target: { value } });
};
const alert = () => screen.getByRole("alert").textContent;

async function askForNewKit() {
	await show("kit");
	await press(m.kit_no_make_new());
	write("kit-password", PASSWORD);
	await press(m.kit_new_action());
}

test("a wrong master password makes no key", async () => {
	await show("kit");
	await press(m.kit_no_make_new());
	write("kit-password", "wrong");
	await press(m.kit_new_action());
	expect(alert()).toBe(m.error_master_password_wrong());
	expect(calls).toEqual([]);
});

test("the new key counts only once its sheet is saved", async () => {
	isSaved = false;
	await askForNewKit();
	expect(screen.getByTestId("kit-recoveryKey").textContent).toBe(
		kit.recoveryKey,
	);
	await press(m.kit_download());
	expect(calls).toEqual(["new key"]);

	isSaved = true;
	await press(m.kit_download());
	expect(calls).toEqual(["new key", "file", "change recoveryKey"]);
	expect(screen.getByText(m.kit_check_title())).toBeTruthy();
});

test("a sheet that was looked at proves its Secret Key and nothing else", async () => {
	await askForNewKit();
	await press(m.kit_download());
	write("last-characters", "7JGLZ");
	await press(m.kit_check());
	expect(message).toBe("The Secret Key on your sheet is right.");
});

test("whoever closes the card before that keeps the old key", async () => {
	await askForNewKit();
	await turnTo(null);
	expect(calls).toEqual(["new key", "forget the key"]);
	await turnTo("kit");
	expect(screen.queryByTestId("kit-recoveryKey")).toBeNull();
});

test("without an answer Bittery asks again, and nobody saves the sheet twice", async () => {
	change = fails("OUTCOME_UNKNOWN");
	await askForNewKit();
	await press(m.kit_download());
	expect(alert()).toContain(m.kit_unknown_title());

	change = made;
	await press(m.kit_unknown_ask());
	expect(calls).toEqual([
		"new key",
		"file",
		"change recoveryKey",
		"change recoveryKey",
	]);
	expect(screen.getByText(m.kit_check_title())).toBeTruthy();
});

async function askForNewEmail(password = PASSWORD) {
	await show("person");
	write("setting-email", ` ${NEW_EMAIL.toUpperCase()} `);
	write("setting-password", password);
	await press(m.save());
}
const enterCode = async (code: string) => {
	const inputs = screen.getByTestId("code-input").querySelectorAll("input");
	await act(async () => {
		for (const [index, input] of inputs.entries())
			fireEvent.change(input, { target: { value: code[index] } });
	});
	await press(m.email_change());
};

test("during a journey neither the Secret Key nor the address can change, and the cards say why", async () => {
	isTravelling = true;
	await show("person");
	expect(document.querySelector("#setting-email[disabled]")).toBeTruthy();
	expect(screen.getByText(m.travel_first_email())).toBeTruthy();
	expect(document.querySelector("#setting-name[disabled]")).toBeNull();

	await turnTo("kit");
	const make = document.querySelector('[data-opens="newSecretKey"]');
	if (!make) throw new Error("The way to a new Secret Key is missing.");
	await act(async () => {
		fireEvent.click(make);
	});
	expect(screen.getByTestId("journey-first").textContent).toContain(
		m.travel_first(),
	);
	expect(document.querySelector("input")).toBeNull();
	expect(calls).toEqual([]);
});

test("the right code changes the address, and a new kit follows", async () => {
	change = (code) => {
		if (code !== "123456")
			throw new RuntimeRequestError("AUTHENTICATION_UNAVAILABLE", "refused");
		return made();
	};
	await askForNewEmail();
	await enterCode("000000");
	expect(alert()).toBe(m.recover_code_wrong());
	await enterCode("123456");
	expect(calls).toEqual([
		`code for ${NEW_EMAIL}`,
		"change with 000000",
		"change with 123456",
		"new key",
	]);
	await waitFor(() => screen.getByTestId("new-kit"));
});

test("whatever goes wrong after the code is said where the person is", async () => {
	change = fails("OUTCOME_UNKNOWN");
	await askForNewEmail();
	await enterCode("123456");
	expect(alert()).toBe(m.email_unknown({ email: NEW_EMAIL }));
	screen.getByTestId("email-code-form");

	change = fails("CREDENTIALS_REJECTED");
	await enterCode("123456");
	screen.getByTestId("person-form");
	expect(alert()).toBe(m.error_master_password_wrong());
	expect(document.activeElement?.id).toBe("setting-password");
});

test("somebody who made a typing error goes back and gets a code for the right address", async () => {
	await askForNewEmail();
	await press(m.ui_back(), "email-code-form");
	expect(screen.queryByTestId("code-input")).toBeNull();
	write("setting-email", "right@brandt.example");
	await press(m.save());
	expect(calls).toEqual([
		`code for ${NEW_EMAIL}`,
		"code for right@brandt.example",
	]);
});

test("a new password that is the current one is refused at its field", async () => {
	change = fails("MASTER_PASSWORD_UNCHANGED");
	await show("password");
	write("password-current", PASSWORD);
	write("password-next", PASSWORD);
	write("password-again", PASSWORD);
	await press(m.password_change());
	expect(alert()).toBe(m.error_master_password_unchanged());
	expect(document.activeElement?.id).toBe("password-next");
	expect(calls).toEqual(["change masterPassword"]);
});

test("whoever has a new password but no new kit yet hears it at once, and stands at the kit", async () => {
	isKitMade = false;
	await show("password");
	write("password-current", PASSWORD);
	write("password-next", "am Seeblick liegt ein Steg");
	write("password-again", "am Seeblick liegt ein Steg");
	await press(m.password_change(), "password-form");
	expect(calls).toEqual(["change masterPassword"]);
	expect(message).toBe(m.kit_is_due());
	expect(openId).toBe("kit");
	expect(screen.getByText(m.kit_what())).toBeTruthy();
});

test("without mail Bittery shows the address once more before it counts", async () => {
	sendsMail = false;
	await askForNewEmail();
	expect(calls).toEqual([`code for ${NEW_EMAIL}`]);
	expect(screen.getByTestId("email-question").textContent).toContain(NEW_EMAIL);
	await press(m.email_change());
	expect(calls).toEqual([
		`code for ${NEW_EMAIL}`,
		"change with null",
		"new key",
	]);
});

test("a wrong master password sends no code", async () => {
	await askForNewEmail("wrong");
	expect(alert()).toBe(m.error_master_password_wrong());
	expect(calls).toEqual([]);
});

async function askForDeletion() {
	await show("delete");
	write("delete-password", PASSWORD);
}
const confirmDeletion = () =>
	act(async () => {
		fireEvent.click(screen.getByTestId("delete-account-confirm"));
	});
const DELETE = `delete ${EMAIL}`;

test("the deletion says what goes, and what it cannot do touches nothing", async () => {
	await askForDeletion();
	const text = screen.getByTestId("delete-account-form").textContent;
	expect(text).toContain(
		m.account_delete_items({ count: 4, vaults: "Private" }),
	);
	expect(text).toContain(m.account_delete_shared());
	// What this Device does not have goes as well, for example during a journey.
	expect(text).toContain("Every vault that only you can see");
	expect(text).toContain("not on this device");
	for (const [answer, says] of [
		[fails("CREDENTIALS_REJECTED"), m.error_master_password_wrong()],
		[() => ({ type: "blocked" }), m.account_delete_blocked()],
		[
			() => ({ type: "confirmationEmailMismatch" }),
			m.account_delete_other_email(),
		],
		[fails("OUTCOME_UNKNOWN"), m.account_delete_unknown()],
	] as const) {
		deletion = answer;
		await confirmDeletion();
		expect(alert()).toBe(says);
	}
	expect(calls).toEqual([DELETE, DELETE, DELETE, DELETE]);

	// The same input finds out what became of the last one.
	deletion = () => ({ type: "deleted", failures: [] });
	await confirmDeletion();
	expect(calls.slice(4)).toEqual([DELETE, "select null", "go to /"]);
});

test("what is left on the device is named until it is gone", async () => {
	await askForDeletion();
	deletion = () => ({ type: "deleted", failures: ["replica"] });
	removal = () => ({ status: "incomplete", failures: ["platformStorage"] });
	await confirmDeletion();
	const areas = () =>
		screen.getByTestId("delete-account-incomplete-areas").textContent;
	expect(areas()).toBe(m.teardown_area_replica());

	// Closing the card forgets nothing, and the Server is not asked again.
	await turnTo(null);
	await turnTo("delete");
	expect(areas()).toBe(m.teardown_area_replica());
	await press(m.outside_silent_retry());
	expect(areas()).toBe(m.teardown_area_platform_storage());

	removal = () => ({ status: "complete", failures: [] });
	await press(m.outside_silent_retry());
	expect(calls).toEqual([
		DELETE,
		"remove account-1",
		"remove account-1",
		"select null",
		"go to /",
	]);
});

test("what somebody has changed in a setting does not go without a question", async () => {
	await show("person");
	await press(m.cancel(), "person-form");
	expect(openId).toBeNull();

	await turnTo("person");
	write("setting-name", "Lena Vogt");
	await press(m.cancel(), "person-form");
	expect(openId).toBe("person");
	const question = () => within(screen.getByTestId("loss-question"));
	expect(screen.getByTestId("loss-question").textContent).toContain(
		m.sign_up_name(),
	);
	await act(async () => {
		fireEvent.click(question().getByText(m.form_stay()));
	});
	expect(
		(document.getElementById("setting-name") as HTMLInputElement).value,
	).toBe("Lena Vogt");

	// Another setting would close this one.
	await act(async () => {
		fireEvent.click(screen.getByRole("button", { name: m.kit() }));
	});
	expect(openId).toBe("person");
	await act(async () => {
		fireEvent.click(question().getByText(m.form_leave()));
	});
	expect(openId).toBe("kit");
});
