import { afterEach, expect, mock, test } from "bun:test";
import type { RuntimeListItem } from "@bittery/client-runtime/presentation";
import { m } from "@bittery/i18n/paraglide/messages";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";

const chosen: { keep: string }[] = [];
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({
		chooseVersion: async (input: { keep: string }) => {
			chosen.push(input);
			return true;
		},
	}),
}));
const { VersionQuestion } = await import("./version-question");
afterEach(cleanup);

const item = (changedBy: RuntimeListItem["changedBy"]) =>
	({
		id: "item",
		accountId: "account",
		category: "login",
		title: "Netflix",
		password: "von Jonas",
		tags: [],
		urls: [],
		changedBy,
		updatedAt: "2026-12-24T11:58:00Z",
		projection: { editGuard: { itemId: "item" } },
		ownVersion: {
			operationId: "operation",
			changedAt: "2026-12-24T12:00:00Z",
			password: "von Lena",
			differs: ["password"],
		},
	}) as unknown as RuntimeListItem;

test("where somebody has left nothing, that is said at once, and there is nothing to copy", () => {
	const { ownVersion, ...theirs } = item({ type: "you" });
	const emptied = {
		...theirs,
		notes: "door at the back",
		ownVersion: { ...ownVersion, differs: ["notes"] },
	} as unknown as RuntimeListItem;
	render(
		<I18nProvider>
			<VersionQuestion
				item={emptied}
				isShown={false}
				onToggleShown={() => {}}
			/>
		</I18nProvider>,
	);
	const own = screen.getByTestId("version-own");
	expect(own.textContent).toContain(m.version_nothing());
	const buttons = (side: HTMLElement) => side.querySelectorAll("button").length;
	expect(buttons(own)).toBe(1);
	expect(buttons(screen.getByTestId("version-theirs"))).toBe(2);
});

const ask = (changedBy: RuntimeListItem["changedBy"], isShown = false) =>
	render(
		<I18nProvider>
			<VersionQuestion
				item={item(changedBy)}
				isShown={isShown}
				onToggleShown={() => {}}
			/>
		</I18nProvider>,
	);

test("it names who was faster, also when nobody may say their name any more", () => {
	ask({ type: "member", name: "Jonas Brandt" });
	expect(screen.getByText(m.version_of({ name: "Jonas" }))).toBeTruthy();
	cleanup();

	ask({ type: "formerMember" });
	expect(screen.getByText(m.version_of_somebody())).toBeTruthy();
	expect(screen.getByRole("alert").textContent).not.toContain(
		m.version_password_device(),
	);
	cleanup();

	ask({ type: "you" });
	expect(screen.getByText(m.version_other_device())).toBeTruthy();
});

test("both passwords stay hidden until somebody asks, and one of them is taken", () => {
	ask({ type: "member", name: "Jonas Brandt" });
	expect(document.body.textContent).not.toContain("von Lena");
	cleanup();

	ask({ type: "member", name: "Jonas Brandt" }, true);
	expect(screen.getByTestId("version-own").textContent).toContain("von Lena");
	expect(screen.getByTestId("version-theirs").textContent).toContain(
		"von Jonas",
	);
	fireEvent.click(screen.getByTestId("version-take-theirs"));
	expect(chosen).toMatchObject([{ keep: "theirs" }]);
});
