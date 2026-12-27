import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import { act, useState } from "react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
} from "../testing/open-account";

/** The button of the browser that leads to a step somebody has seen before. */
let goForward: (step: string) => void;
// The steps without the history of a browser.
mock.module("./use-step", () => ({
	useStep: (
		steps: readonly string[],
		isReachable: (step: string) => boolean,
	) => {
		const [past, setPast] = useState([steps[0] ?? ""]);
		const step = past.at(-1) ?? "";
		goForward = (next) => setPast([...past, next]);
		return {
			step: isReachable(step) ? step : steps[0],
			goTo: (next: string) => setPast([...past, next]),
			goBack: () => setPast(past.slice(0, -1)),
		};
	},
}));
mock.module("./use-sign-up-is-open", () => ({
	useSignUpIsOpen: () => ({ isOpen: false, isSilent: false }),
}));
let sendsMail: boolean;
mock.module("../runtime/use-server-meta", () => ({
	useServerSendsMail: () => sendsMail,
}));
const { AccountServerContext } = await import("./account-server");
const { SignInSteps } = await import("./sign-in-steps");
const { RecoverPage } = await import("./recover-page");

beforeEach(() => {
	sendsMail = true;
});
afterEach(cleanup);

const field = (id: string) => document.getElementById(id) as HTMLInputElement;

const RECOVERY_KEY = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK";
const enterKey = () => {
	fireEvent.change(field("recoveryKey"), { target: { value: RECOVERY_KEY } });
	fireEvent.submit(field("recoveryKey").closest("form") as HTMLFormElement);
};

async function open(isRecovery: boolean) {
	const account = await openAccounts();
	Object.assign(account.runtime, {
		sendRecoveryCode: async () => sendsMail,
		verifyRecovery: async () => true,
		discardAccountSetup: async () => {},
	});
	const server = {
		url: "https://home.example.test",
		api: { auth: { checkEmail: async () => ({ data: {} }) } },
	};
	account.render(
		<AccountServerContext.Provider value={server as never}>
			{isRecovery ? <RecoverPage /> : <SignInSteps />}
		</AccountServerContext.Provider>,
	);
	const send = async (form: string) => {
		fireEvent.submit(screen.getByTestId(form));
		await account.settled();
	};
	const goBack = async () => {
		fireEvent.click(screen.getByText("Back"));
		await account.settled();
	};
	return { ...account, send, goBack };
}

test("a key belongs to the address that it was written for", async () => {
	const { runtime, send, goBack } = await open(false);
	const signInAs = async (email: string) => {
		fireEvent.change(field("email"), { target: { value: email } });
		await send("signin-form");
	};
	await signInAs("ada@example.test");
	fireEvent.change(field("secretKey"), { target: { value: "A3-7QKM2P" } });
	expect(field("secretKey").value).toBe("A3-7QKM2P");
	// Whoever only looks at the address again keeps it.
	await goBack();
	await signInAs("ada@example.test");
	expect(field("secretKey").value).toBe("A3-7QKM2P");
	await goBack();
	await signInAs("ben@example.test");
	expect(field("secretKey").value).toBe("");
	await runtime.close();
});

test("a Recovery Key belongs to its address as well", async () => {
	const { runtime, send, goBack } = await open(true);
	const proveAs = async (email: string) => {
		fireEvent.change(field("email"), { target: { value: email } });
		await send("recover-email-form");
		const [first] = screen.getByTestId("code-input").querySelectorAll("input");
		fireEvent.change(first as Element, { target: { value: "123456" } });
		await send("recover-code-form");
	};
	await proveAs("ada@example.test");
	fireEvent.change(field("recoveryKey"), { target: { value: "R1-4TNQ2K" } });
	expect(field("recoveryKey").value).toBe("R1-4TNQ2K");
	await goBack();
	await goBack();
	await proveAs("ben@example.test");
	expect(field("recoveryKey").value).toBe("");
	await runtime.close();
});

test("a Server without mail asks for the Recovery Key and for no code", async () => {
	sendsMail = false;
	const { runtime, send, goBack } = await open(true);
	expect(screen.queryByText("Send code")).toBeNull();
	expect(document.body.textContent).not.toContain("a code from an email");
	fireEvent.change(field("email"), { target: { value: "kim@example.test" } });
	await send("recover-email-form");
	expect(screen.queryByTestId("code-input")).toBeNull();
	expect(field("recoveryKey").value).toBe("");
	await goBack();
	expect(field("email").value).toBe("kim@example.test");
	await runtime.close();
});

test("whoever waits for a code that never comes goes on without it", async () => {
	const { runtime, send, goBack, settled } = await open(true);
	fireEvent.change(field("email"), { target: { value: "kim@example.test" } });
	await send("recover-email-form");
	sendsMail = false;
	fireEvent.click(screen.getByText("Send again"));
	await settled();
	expect(field("recoveryKey").value).toBe("");
	expect(screen.queryByTestId("code-input")).toBeNull();
	// The way back does not lead to the code either.
	await goBack();
	expect(screen.queryByTestId("code-input")).toBeNull();
	expect(field("email").value).toBe("kim@example.test");
	await runtime.close();
});

test("an answer about the address before does not disturb the next one", async () => {
	sendsMail = false;
	const { runtime, send, goBack, settled } = await open(true);
	let refuse = (_: Error) => {};
	Object.assign(runtime, {
		prepareRecovery: () =>
			new Promise((_, reject) => {
				refuse = reject;
			}),
	});
	const beginAs = async (email: string) => {
		fireEvent.change(field("email"), { target: { value: email } });
		await send("recover-email-form");
	};
	await beginAs("ada@example.test");
	enterKey();
	await settled();
	await goBack();
	await beginAs("ben@example.test");
	refuse(new Error("ended meanwhile"));
	await settled();
	expect(screen.queryByTestId("recover-ended")).toBeNull();
	expect(field("recoveryKey").value).toBe("");
	await runtime.close();
});

test("a kit is worth nothing any more once its keys are made again", async () => {
	sendsMail = false;
	const { runtime, send, goBack, settled } = await open(true);
	Object.assign(runtime, {
		prepareRecovery: async () => ({ email: "", serverUrl: "" }),
	});
	fireEvent.change(field("email"), { target: { value: "kim@example.test" } });
	await send("recover-email-form");
	enterKey();
	await settled();
	expect(screen.queryByTestId("recover-password-form")).not.toBeNull();
	await goBack();
	// Core makes other keys now, whoever still waits for the answer.
	Object.assign(runtime, { prepareRecovery: () => new Promise(() => {}) });
	enterKey();
	await settled();
	act(() => goForward("password"));
	expect(screen.queryByTestId("recover-password-form")).toBeNull();
	expect(field("email").value).toBe("kim@example.test");
	await runtime.close();
});

test("whoever begins again has left the recovery before, also without an answer", async () => {
	sendsMail = false;
	const { runtime, send, goBack } = await open(true);
	fireEvent.change(field("email"), { target: { value: "kim@example.test" } });
	await send("recover-email-form");
	expect(field("recoveryKey")).not.toBeNull();
	await goBack();
	Object.assign(runtime, {
		sendRecoveryCode: async () => {
			throw new Error("no connection");
		},
	});
	await send("recover-email-form");
	act(() => goForward("recoveryKey"));
	expect(field("recoveryKey")).toBeNull();
	await runtime.close();
});
