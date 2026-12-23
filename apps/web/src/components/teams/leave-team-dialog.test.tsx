import "../../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, describe, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	cleanup,
	fireEvent,
	render,
	waitFor,
	within,
} from "@testing-library/react";

globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;

let settle: (failure?: Error) => void = () => {};
const leaveTeam = mock(
	(_input: object) =>
		new Promise<void>((resolve, reject) => {
			settle = (failure) => (failure ? reject(failure) : resolve());
		}),
);
const success = mock((_message: string) => {});
const failed = mock((_message: string) => {});
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({ leaveTeam }),
	useRuntimeSession: () => ({ state: "unlocked", accountId: "account-1" }),
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));

const { LeaveTeamDialog } = await import("./leave-team-dialog");

afterEach(() => {
	cleanup();
	for (const spy of [leaveTeam, success, failed]) spy.mockClear();
});

async function leave() {
	const view = render(
		<QueryClientProvider client={new QueryClient()}>
			<LeaveTeamDialog teamId="team-1" teamName="Team" />
		</QueryClientProvider>,
	);
	fireEvent.click(
		view.getByRole("button", { name: "team_leave_dialog_trigger" }),
	);
	fireEvent.click(
		within(view.getByRole("alertdialog")).getByRole("button", {
			name: "team_leave_dialog_action_confirm",
		}),
	);
	await waitFor(() => expect(leaveTeam).toHaveBeenCalledTimes(1));
	expect(leaveTeam.mock.calls[0]).toEqual([
		{ accountId: "account-1", teamId: "team-1" },
	]);
	return view;
}

describe("Leaving a Team", () => {
	test("tells the person that it worked although the page is gone by then", async () => {
		const view = await leave();
		// The Session ends with the membership, which replaces the whole page.
		view.unmount();
		settle();
		await waitFor(() =>
			expect(success).toHaveBeenCalledWith("team_leave_dialog_toast_left"),
		);
	});

	test("a refused request can be tried again", async () => {
		const view = await leave();
		const refusal = new RuntimeRequestError("ACCESS_DENIED", "refused");
		settle(refusal);
		await waitFor(() =>
			expect(failed).toHaveBeenCalledWith(errorText(refusal)),
		);
		expect(
			view
				.getByRole("button", { name: "team_leave_dialog_trigger" })
				.hasAttribute("disabled"),
		).toBe(false);
	});
});
