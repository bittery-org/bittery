import { afterEach, beforeEach, expect, jest, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import type {
	AnswerBrowserArgs,
	BrowserQuestion,
	BrowserRefusal,
} from "../generated/tauri-commands";

const person = (accountId: string, access = "unlocked") => ({
	accountId,
	access,
	displayIdentity: {
		email: `${accountId}@brandt.example`,
		serverUrl:
			accountId === "work" ? "http://127.0.0.1:0" : "https://brandt.example",
	},
});
const session = {
	accountId: "lena",
	accounts: [person("work"), person("lena"), person("old", "locked")],
};
const app = {
	question: null as BrowserQuestion | null,
	hasFinger: false,
	refusal: null as BrowserRefusal | null,
	answers: [] as AnswerBrowserArgs[],
	changed: () => {},
};
mock.module("./native", () => ({
	browserQuestion: async () => app.question,
	listenBrowserAsks: async (listener: () => void) => {
		app.changed = listener;
		return () => {};
	},
	answerBrowser: async (answer: AnswerBrowserArgs) => {
		app.answers.push(answer);
		if (app.refusal) throw app.refusal;
	},
}));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeSession: () => session,
	useRuntimeClient: () => ({}),
}));
mock.module("@bittery/app", () => ({
	useAttempt: () => ({
		isRunning: false,
		run: (work: () => Promise<void>) => work(),
	}),
	useBiometrics: () => ({
		data: {
			hardware: { kind: "touchId" },
			accounts: [{ accountId: "lena", enabled: app.hasFinger, failure: null }],
		},
	}),
	wayOf: () => "Touch ID",
}));
const { BrowserAsks } = await import("./browser-question");

// The yes waits for the person. A slow computer must not use up that time before the test has looked.
beforeEach(() => {
	jest.useFakeTimers();
});
const pass = (ms: number) => act(() => void jest.advanceTimersByTime(ms));
/** What was asked of the app has been answered. */
const settle = () => act(async () => {});

afterEach(() => {
	cleanup();
	jest.useRealTimers();
	Object.assign(app, { question: null, hasFinger: false, refusal: null });
	app.answers.length = 0;
});

async function show(
	browser: string | null = "Google Chrome",
	twoAsked = false,
	passkey: BrowserQuestion["passkey"] = null,
) {
	app.question = { id: "1", browser, twoAsked, passkey };
	render(
		<I18nProvider>
			<QueryClientProvider client={new QueryClient()}>
				<BrowserAsks />
			</QueryClientProvider>
		</I18nProvider>,
	);
	await settle();
	return screen.getByTestId("browser-question");
}
const button = (name: string) =>
	screen.getByRole<HTMLButtonElement>("button", { name });
const NO = { id: "1", masterPassword: null, promptMessage: null };
const OPEN = ["lena", "work"];

test("it says who asks and what that means, and the yes waits for the person", async () => {
	const question = await show();
	expect(question.textContent).toContain("Connect Google Chrome");
	expect(question.textContent).toContain("Did you ask to connect");
	// An Account on the in-process Server is eligible too. The active Account comes first.
	const shown = screen.getAllByRole("listitem").map((it) => it.textContent);
	expect(shown).toEqual(["lena@brandt.example", "work@brandt.example"]);
	expect(question.textContent).toContain(
		"for these 2 accounts while they are unlocked",
	);
	expect(document.activeElement === button("Connect")).toBe(false);

	const field = screen.getByLabelText("Master password");
	fireEvent.input(field, { target: { value: "right" } });
	expect(button("Connect").disabled).toBe(true);
	fireEvent.click(button("Connect"));
	expect(app.answers).toEqual([]);
	pass(699);
	expect(button("Connect").disabled).toBe(true);
	pass(1);
	expect(button("Connect").disabled).toBe(false);
	fireEvent.click(button("Connect"));
	expect(app.answers).toEqual([
		{ ...NO, accountIds: OPEN, masterPassword: "right" },
	]);
});

test("a no hands nothing over, and neither does a yes without the password", async () => {
	await show(null);
	pass(700);
	expect(button("Connect").disabled).toBe(true);
	fireEvent.click(button("No"));
	expect(app.answers).toEqual([{ ...NO, accountIds: OPEN }]);
});

test("a finger is enough, and when it fails the password takes its place", async () => {
	app.hasFinger = true;
	app.refusal = "noFinger";
	await show();
	expect(screen.queryByLabelText("Master password") === null).toBe(true);
	const yes = button("Connect with Touch ID");
	pass(700);
	expect(yes.disabled).toBe(false);
	fireEvent.click(yes);
	await settle();
	const field = screen.getByLabelText("Master password");
	expect(app.answers[0]?.promptMessage).toContain("connect your browser");
	expect(app.answers[0]?.masterPassword).toBeNull();

	app.refusal = "wrongPassword";
	fireEvent.input(field, { target: { value: "wrong" } });
	fireEvent.click(button("Connect"));
	await settle();
	expect(app.answers).toHaveLength(2);
	expect(app.answers[1]?.masterPassword).toBe("wrong");
	expect(screen.getByTestId("browser-question")).toBeTruthy();
});

test("when two have asked it says so, and somebody can try again", async () => {
	const notice = await show(null, true);
	expect(notice.textContent).toContain("Two programs asked at the same time");
	expect(notice.textContent).toContain("given nothing to either");
	expect(screen.queryByRole("button", { name: "Connect" }) === null).toBe(true);
	fireEvent.click(button("Got it"));
	expect(app.answers).toEqual([]);
	pass(700);
	expect(button("Got it").disabled).toBe(false);
	fireEvent.click(button("Got it"));
	expect(app.answers).toEqual([{ ...NO, accountIds: [] }]);
});

test("the question goes when nobody waits for it any more", async () => {
	await show();
	app.question = null;
	app.changed();
	// Not the element itself: whatever does not fit is written out whole, with everything that hangs on it.
	await settle();
	expect(screen.queryByTestId("browser-question") !== null).toBe(false);
});

test("passkey verification names only the chosen Account and site and needs its password", async () => {
	app.hasFinger = true;
	const prompt = await show(null, false, {
		origin: "https://shop.example",
		accountId: "work",
		creating: false,
	});
	expect(prompt.textContent).toContain("https://shop.example");
	expect(prompt.textContent).toContain("work@brandt.example");
	expect(prompt.textContent).not.toContain("lena@brandt.example");
	fireEvent.input(screen.getByLabelText("Master password"), {
		target: { value: "proof" },
	});
	pass(700);
	expect(button("Continue").disabled).toBe(false);
	fireEvent.click(button("Continue"));
	expect(app.answers).toEqual([
		{ ...NO, accountIds: ["work"], masterPassword: "proof" },
	]);
});
