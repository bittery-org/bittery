import { afterEach, expect, mock, test } from "bun:test";
import {
	type RuntimeBiometricAvailability,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";

type Failure = RuntimeBiometricAvailability["accounts"][number]["failure"];
let availability: { hasHardware: boolean; enabled: boolean; failure: Failure };
let answer: Failure;
const prompts: string[][] = [];

const accounts = [
	{
		accountId: "mine",
		access: "locked",
		displayIdentity: {
			name: "Lena Brandt",
			email: "lena@brandt.example",
			serverUrl: "https://bittery.brandt.example",
		},
	},
];
const session = { state: "locked", accountId: "mine", accounts };
const client = {
	session: () => ({ getSnapshot: () => session }),
	biometricAvailability: async () => ({
		hardware: {
			hasHardware: availability.hasHardware,
			isEnrolled: availability.hasHardware,
			kind: availability.hasHardware ? "touchId" : null,
		},
		accounts: [{ accountId: "mine", ...availability }],
	}),
	quickUnlock: async () => {
		throw new RuntimeRequestError("CREDENTIALS_REJECTED", "");
	},
	biometricUnlock: async ({ accountIds }: { accountIds: string[] }) => {
		prompts.push(accountIds);
		return [{ accountId: "mine", failure: answer }];
	},
};
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
	useRuntimeSession: () => session,
}));
mock.module("@tanstack/react-router", () => ({
	Link: () => null,
	useNavigate: () => () => {},
	useHydrated: () => true,
}));
const { UnlockPage } = await import("./unlock-page");

// The page of the test does not move.
Element.prototype.animate = (() => {}) as unknown as Element["animate"];

afterEach(() => {
	cleanup();
	prompts.length = 0;
});

function show(onOpen = () => {}) {
	render(
		<I18nProvider>
			<QueryClientProvider client={new QueryClient()}>
				<UnlockPage onOpen={onOpen} />
			</QueryClientProvider>
		</I18nProvider>,
	);
}
const said = () => screen.getByTestId("unlock-said").textContent;

test("a finger opens the Account, and a written password takes the place of the button", async () => {
	availability = { hasHardware: true, enabled: true, failure: null };
	answer = null;
	const opened = mock(() => {});
	show(opened);
	const button = await screen.findByTestId("unlock-biometric");
	expect(button.textContent).toBe("Touch ID");

	const field = screen.getByLabelText<HTMLInputElement>("Master password");
	fireEvent.input(field, { target: { value: "c" } });
	expect(screen.getByTestId("unlock-submit").textContent).toBe("Unlock");
	fireEvent.input(field, { target: { value: "" } });

	fireEvent.click(screen.getByTestId("unlock-biometric"));
	await waitFor(() => expect(opened).toHaveBeenCalledTimes(1));
	expect(prompts).toEqual([["mine"]]);
});

test("whoever takes the finger away has said nothing wrong, and a finger that fails leads to the password", async () => {
	availability = { hasHardware: true, enabled: true, failure: null };
	answer = "cancelled";
	const opened = mock(() => {});
	show(opened);
	const before = await screen
		.findByTestId("unlock-biometric")
		.then(() => said());
	fireEvent.click(screen.getByTestId("unlock-biometric"));
	await waitFor(() => expect(prompts).toHaveLength(1));
	expect(said()).toBe(before);

	answer = "lockedOut";
	await waitFor(() =>
		expect(
			screen.getByTestId("unlock-biometric").hasAttribute("disabled"),
		).toBe(false),
	);
	fireEvent.click(screen.getByTestId("unlock-biometric"));
	await waitFor(() =>
		expect(said()).toBe("That did not work. Use your master password."),
	);
	screen.getByTestId("unlock-submit");
	expect(opened).not.toHaveBeenCalled();
});

test("without a sensor, or when the password is due, only the password is asked for", async () => {
	availability = { hasHardware: false, enabled: false, failure: "unavailable" };
	show();
	await Bun.sleep(20);
	expect(screen.queryByTestId("unlock-biometric")).toBeNull();
	expect(said()).toBe("Bittery is locked");
	cleanup();

	availability = {
		hasHardware: true,
		enabled: true,
		failure: "passwordRequired",
	};
	show();
	await waitFor(() => expect(said()).toStartWith("Today you need your master"));
	expect(screen.queryByTestId("unlock-biometric")).toBeNull();
});

test("once the Session has ended, the first wrong password already names the way out", async () => {
	availability = { hasHardware: false, enabled: false, failure: "unavailable" };
	Object.assign(session, { waitingReason: "reauthenticationRequired" });
	show();
	const field = screen.getByLabelText<HTMLInputElement>("Master password");
	fireEvent.input(field, {
		target: { value: "right, with an old Secret Key" },
	});
	fireEvent.click(screen.getByTestId("unlock-submit"));
	await waitFor(() => expect(said()).toContain("Secret Key"));
});
