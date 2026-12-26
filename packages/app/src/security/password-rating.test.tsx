import { afterEach, expect, mock, test } from "bun:test";
import type { NewPassword } from "@bittery/client-runtime/client";
import {
	cleanup,
	login,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

/** What guesses passwords takes this long for each of them. */
const TAKES_MS = 3;
let isLoaded = false;
let clock = 0;
mock.module("@bittery/shared/password-analysis", () => {
	isLoaded = true;
	const isWeakPassword = (password: string) => {
		clock += TAKES_MS;
		return password === "1234";
	};
	return {
		isWeakPassword,
		ratePassword: (password: string) =>
			isWeakPassword(password) ? "weak" : "strong",
	};
});
const { ItemsProvider } = await import("../items/items-provider");
const { Quality } = await import("../items/entry/password-maker");
const { PasswordReportProvider, usePasswordReport } = await import(
	"./password-reports"
);
afterEach(cleanup);

const made = { strength: "strong", recipe: { type: "characters" } };
const quality = (password: string, how: object | null) => (
	<Quality
		password={password}
		made={how as NewPassword | null}
		hasLength={false}
	/>
);

test("a password that Bittery has made needs no guessing", async () => {
	const { render, settled } = await openAccounts("ada");
	render(quality("made by Bittery", made));
	await settled();
	expect(screen.getByText("Strong")).toBeTruthy();
	expect(isLoaded).toBe(false);
});

const Report = () => <output>{usePasswordReport()?.toDo ?? "looking"}</output>;
const answer = () => document.querySelector("output")?.textContent;

test("without a password there is nothing to load, and with many the page never stands still for long", async () => {
	const account = await openAccounts("ada");
	const show = (...passwords: (string | undefined)[]) =>
		account.show(
			[vault("Home")],
			passwords.map((password, index) =>
				login(`Item ${index}`, "Home", { password }),
			),
		);
	await show(undefined);
	const { now } = performance;
	/** How long it has worked between two pauses. */
	const stretches: number[] = [];
	let restedAt = clock;
	performance.now = () => clock;
	globalThis.requestIdleCallback = (work) => {
		stretches.push(clock - restedAt);
		restedAt = clock;
		return Number(setTimeout(work));
	};
	try {
		account.render(
			<ItemsProvider>
				<PasswordReportProvider>
					<Report />
				</PasswordReportProvider>
			</ItemsProvider>,
		);
		await account.settled();
		expect(isLoaded).toBe(false);
		expect(answer()).toBe("0");

		await show(
			"1234",
			...Array.from({ length: 40 }, (_, index) => `p${index}`),
		);
		for (let turn = 0; turn < 200 && answer() !== "1"; turn += 1) {
			await Bun.sleep(1);
			await account.settled();
		}
		expect(answer()).toBe("1");
		stretches.push(clock - restedAt);
		expect(Math.max(...stretches)).toBeLessThan(8 + TAKES_MS);
		expect(stretches.length).toBeLessThan(41 / 2);
	} finally {
		performance.now = now;
	}
});

test("what somebody writes has its place at once, and its word a moment later", async () => {
	const { render, settled } = await openAccounts("ada");
	render(quality("1234", null));
	const word = () => screen.getByText("Easy to guess");
	const isSeen = () => !word().className.includes("invisible");
	expect(isSeen()).toBe(false);
	await settled();
	await settled();
	expect(isSeen()).toBe(true);
});
