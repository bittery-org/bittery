import "../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, beforeEach, expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type { AccountStatus } from "@bittery/client-runtime/protocol";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import {
	act,
	cleanup,
	fireEvent,
	render,
	within,
} from "@testing-library/react";
import { I18nProvider } from "../providers/i18n-provider";
import { LostChangesNotice } from "./lost-changes-notice";
import { ResetLocalData } from "./reset-local-data";

const domGlobals = ["Event", "CustomEvent", "NodeFilter"] as const;
const originals = new Map(
	domGlobals.map((key) => [
		key,
		Object.getOwnPropertyDescriptor(globalThis, key),
	]),
);
beforeEach(() => {
	for (const key of domGlobals)
		Object.defineProperty(globalThis, key, {
			configurable: true,
			value: window[key],
		});
});
afterEach(async () => {
	cleanup();
	// Radix releases its focus scope on a timer; keep DOM globals until that cleanup settles.
	await new Promise<void>((resolve) => setTimeout(resolve, 0));
	for (const key of domGlobals) {
		const original = originals.get(key);
		if (original) Object.defineProperty(globalThis, key, original);
		else Reflect.deleteProperty(globalThis, key);
	}
});

const identity = (email: string) => ({
	email,
	name: "Name",
	teamName: null,
	teamAvatarUrl: null,
	serverUrl: "https://vault.example.com",
	secretKeyHint: "A3",
});

function setup(onReset = () => {}) {
	const fake = createFakeRuntimeTransport();
	const client = createRuntimeClient({ transport: fake });
	const view = render(
		<I18nProvider>
			<RuntimeProvider client={client}>
				<ResetLocalData onReset={onReset} />
				<LostChangesNotice />
			</RuntimeProvider>
		</I18nProvider>,
	);
	const answer = (value: object) =>
		act(async () => {
			await fake.settled();
			fake.answer(value as never);
			await fake.settled();
		});
	const requests = () =>
		fake.calls.flatMap((call) =>
			call.type === "request" ? [call.requestJson] : [],
		);
	return { fake, view, answer, requests };
}

const click = (scope: ReturnType<typeof within>, name: string) =>
	act(async () => {
		fireEvent.click(scope.getByRole("button", { name }));
	});

test("names every Account that loses changes before anything is deleted", async () => {
	let resets = 0;
	const { view, answer, requests } = setup(() => {
		resets += 1;
	});
	await click(view, "Reset local data");
	await answer({
		type: "succeeded",
		value: {
			type: "localData",
			accounts: [
				{
					accountId: "a",
					displayIdentity: identity("a@x.io"),
					unsentChanges: 3,
				},
				{
					accountId: "b",
					displayIdentity: identity("b@x.io"),
					unsentChanges: 0,
				},
				{ accountId: "c", displayIdentity: null, unsentChanges: null },
			],
		},
	});
	const dialog = within(view.getByTestId("reset-local-data-dialog"));
	expect(
		dialog.getAllByRole("listitem").map((entry) => entry.textContent),
	).toEqual([
		"a@x.io3 unsent changes will be lost.",
		"cThe unsent changes of this account cannot be counted. If there are any, they will be lost.",
	]);
	dialog.getByText(/Your Secret Key and quick unlock stay/);
	expect(requests()).toEqual(['{"type":"inspectLocalData"}']);

	await click(dialog, "Reset local data");
	await answer({
		type: "failed",
		value: { code: "STORAGE_UNAVAILABLE", message: "PRIVATE_DETAIL" },
	});
	expect(dialog.getByRole("alert").textContent).toBe(
		"The reset is not finished. Close other Bittery tabs and try again.",
	);
	expect(resets).toBe(0);

	await click(dialog, "Reset local data");
	await answer({ type: "succeeded", value: { type: "localDataReset" } });
	expect(resets).toBe(1);
});

test("a lost change stays on screen until the person confirms it", async () => {
	const { fake, view, requests } = setup();
	const status = (lostChanges?: number): AccountStatus => ({
		accountId: "a",
		access: "locked",
		displayIdentity: identity("a@x.io"),
		failure: null,
		replicaRevision: "1",
		unlockCapabilities: { password: true, desktop: false, signIn: true },
		...(lostChanges === undefined ? {} : { lostChanges }),
	});
	const publish = (lostChanges?: number) =>
		act(async () => {
			await fake.settled();
			fake.publish({
				type: "runtimeStatus",
				value: {
					accountId: null,
					revision: String(lostChanges ?? 9),
					accounts: [status(lostChanges)],
					closed: false,
				},
			} as never);
		});
	await publish(1);
	const dialog = within(view.getByTestId("lost-changes-dialog"));
	expect(dialog.getByRole("listitem").textContent).toBe("a@x.io1 change");
	await click(dialog, "OK");
	expect(requests()).toEqual([
		'{"type":"acknowledgeLostChanges","accountId":"a"}',
	]);
	expect(view.queryByTestId("lost-changes-dialog")).not.toBeNull();
	await publish();
	expect(view.queryByTestId("lost-changes-dialog")).toBeNull();
});
