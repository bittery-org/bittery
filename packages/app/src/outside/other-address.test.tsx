import { afterEach, expect, mock, test } from "bun:test";
import { useState } from "react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
} from "../testing/open-account";

// The steps without the history of a browser.
mock.module("./use-step", () => ({
	useStep: (
		steps: readonly string[],
		isReachable: (step: string) => boolean,
	) => {
		const [past, setPast] = useState([steps[0] ?? ""]);
		const step = past.at(-1) ?? "";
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
mock.module("../runtime/use-server-meta", () => ({
	useServerSendsMail: () => true,
}));
const { AccountServerContext } = await import("./account-server");
const { SignInSteps } = await import("./sign-in-steps");
const { RecoverPage } = await import("./recover-page");

afterEach(cleanup);

const field = (id: string) => document.getElementById(id) as HTMLInputElement;

async function open(isRecovery: boolean) {
	const account = await openAccounts();
	Object.assign(account.runtime, {
		sendRecoveryCode: async () => {},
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
