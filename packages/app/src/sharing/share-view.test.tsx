import { afterEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { useState } from "react";
import type { Item } from "../items/items-provider";

const createShare = mock(async (_input: object): Promise<object> => ({}));
const asked = mock((_loss: string | null) => {});
let card: { view: string | undefined; openId: string } = {
	view: "share",
	openId: "a",
};
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({ createShare }),
	useAccountPresentationState: () => useState(null),
	useRuntimeMutation: ({
		mutationFn,
	}: {
		mutationFn: (input: object) => Promise<object>;
	}) => ({ mutateAsync: mutationFn }),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
mock.module("../items/item-actions", () => ({
	useItemActions: () => ({
		view: card.view,
		closeView: () => {},
		canWrite: () => false,
		show: () => {},
	}),
}));
mock.module("../items/items-provider", () => ({
	useItems: () => ({ accountId: "account", vaults: [] }),
}));
mock.module("../items/open-item", () => ({
	useOpenItem: () => ({ openId: card.openId }),
}));
mock.module("../items/move-chooser", () => ({ MoveChooser: () => null }));
mock.module("../platform", () => ({ usePlatform: () => ({}) }));
mock.module("../runtime/use-server-sends-mail", () => ({
	useServerSendsMail: () => true,
}));
mock.module("../runtime/use-runtime-share-history", () => ({
	useRuntimeShareHistory: () => ({ links: [] }),
}));
mock.module("../frame/leaving", () => ({
	useLoss: (loss: { title: string } | null) => asked(loss?.title ?? null),
}));
mock.module("./share-preview", () => ({ SharePreview: () => null }));
const { CreatedLinkProvider } = await import("./created-link");
const { ShareView } = await import("./share-view");

afterEach(() => {
	cleanup();
	createShare.mockReset();
	asked.mockClear();
	card = { view: "share", openId: "a" };
	more = {};
});

let more: Partial<Item> = {};
const item = (id: string) =>
	({ id, accountId: "account", title: id, ...more }) as unknown as Item;
/** The page with one card, which shows the Item, or the form to share it. */
const page = () => (
	<CreatedLinkProvider>
		{card.view === "share" && (
			<ShareView key={card.openId} item={item(card.openId)} />
		)}
	</CreatedLinkProvider>
);
const link = (url: string) => ({
	type: "shareLinkCreated",
	link: { shareUrl: url, expiresAt: "2099-01-02T03:04:05Z" },
});
const submit = () => fireEvent.click(screen.getByTestId("share-create-button"));
const shownLink = () => screen.queryByTestId("share-link-value")?.textContent;

test("a link that arrives after somebody left waits until they share this Item again, and only this one", async () => {
	let arrive = (_answer: object) => {};
	createShare.mockImplementationOnce(
		() =>
			new Promise((resolve) => {
				arrive = resolve;
			}),
	);
	const { rerender } = render(page());
	submit();
	card = { view: undefined, openId: "a" };
	rerender(page());
	await act(async () => arrive(link("https://share.test/a#secret")));
	card = { view: "share", openId: "b" };
	rerender(page());
	expect(shownLink()).toBeUndefined();
	card = { view: "share", openId: "a" };
	rerender(page());
	expect(shownLink()).toBe("https://share.test/a#secret");
	expect(asked).toHaveBeenLastCalledWith("share_leave_title");

	// Somebody has seen it and left. Now nobody has it any more.
	card = { view: undefined, openId: "a" };
	rerender(page());
	card = { view: "share", openId: "a" };
	rerender(page());
	expect(shownLink()).toBeUndefined();
	expect(screen.getByTestId("share-form")).toBeTruthy();
});

test("a failure stays readable until the next attempt", async () => {
	createShare.mockImplementationOnce(async () => {
		throw new RuntimeRequestError("CONNECTION_REQUIRED", "unreachable");
	});
	createShare.mockImplementationOnce(async () =>
		link("https://share.test/a#b"),
	);
	render(page());
	submit();
	await act(async () => {});
	expect(screen.getByRole("alert").textContent).toBe("share_needs_server");
	submit();
	await act(async () => {});
	expect(screen.queryByRole("alert")).toBeNull();
	expect(shownLink()).toBe("https://share.test/a#b");
});

test("only one person needs an address, and gets no link without one", async () => {
	createShare.mockImplementationOnce(async () =>
		link("https://share.test/a#b"),
	);
	render(page());
	fireEvent.click(screen.getByRole("radio", { name: "share_one_person" }));
	submit();
	expect(screen.getByRole("alert").textContent).toBe("form_problem_email");
	expect(createShare).not.toHaveBeenCalled();
	fireEvent.change(screen.getByTestId("share-email"), {
		target: { value: " Lisa@Example.org " },
	});
	submit();
	await act(async () => {});
	expect(createShare.mock.calls[0]?.[0]).toMatchObject({
		draft: {
			accessMode: "email-restricted",
			allowedEmails: ["lisa@example.org"],
		},
	});
});

test("whoever shares right after a change that was refused reads that nothing was shared", async () => {
	createShare.mockImplementationOnce(async () => {
		throw new RuntimeRequestError("NOT_APPLIED", "the edit was refused");
	});
	render(page());
	submit();
	await act(async () => {});
	expect(screen.getByRole("alert").textContent).toBe("share_change_refused");
	expect(shownLink()).toBeUndefined();
});

test("a link names the sender, and takes a one-time code along only if somebody wants that", async () => {
	createShare.mockImplementation(async () => ({
		type: "shareLinkRefused",
		reason: "readOnly",
	}));
	const sent = async () => {
		submit();
		await act(async () => {});
		const [input] = createShare.mock.calls.at(-1) ?? [];
		const { showSenderName, includeOneTimeSecret } = (
			input as { draft: Record<string, unknown> }
		).draft;
		return { showSenderName, includeOneTimeSecret };
	};
	more = { category: "login", totpSecret: "JBSW" } as Partial<Item>;
	render(page());
	expect(await sent()).toEqual({
		showSenderName: true,
		includeOneTimeSecret: false,
	});
	fireEvent.click(screen.getByTestId("share-name"));
	fireEvent.click(screen.getByTestId("share-code"));
	expect(await sent()).toEqual({
		showSenderName: false,
		includeOneTimeSecret: true,
	});
	cleanup();
	// There is nothing else to share in it.
	more = { category: "totp", totpSecret: "JBSW" } as Partial<Item>;
	render(page());
	expect(screen.queryByTestId("share-code")).toBeNull();
	expect(await sent()).toMatchObject({ includeOneTimeSecret: true });
});
