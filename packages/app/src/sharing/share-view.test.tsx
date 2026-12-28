import { afterEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { useRef, useState } from "react";
import type { Item } from "../items/items-provider";

type Loss = { title: string; text: string } | null;
const createShare = mock(async (_input: object): Promise<object> => ({}));
const asked = mock((_loss: string | null) => {});
/** What a question before leaving says. */
let warning = "";
let card: { view: string | undefined; openId: string } = {
	view: "share",
	openId: "a",
};
let offline: { completeAt: string | null } | null = null;
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({ createShare }),
	useRuntimeSession: () => ({ offline }),
	useAccountPresentationState: () => {
		const [value, setValue] = useState<unknown>(null);
		const current = useRef(value);
		const set = (next: unknown) => {
			current.current = next;
			setValue(next);
		};
		return [value, set, () => current.current];
	},
	useRuntimeMutation: ({
		mutationFn,
	}: {
		mutationFn: (input: object) => Promise<object>;
	}) => ({ mutateAsync: mutationFn }),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy(
			{},
			{
				get:
					(_target, key) =>
					(input: object = {}) =>
						[String(key), ...Object.values(input)].join(" "),
			},
		),
	}),
}));
mock.module("../items/item-actions", () => ({
	useItemActions: () => ({
		view: card.view,
		closeView: () => {},
		canWrite: () => team,
		show: () => {},
	}),
}));
mock.module("../items/items-provider", () => ({
	useItems: () => ({
		accountId: "account",
		vaults: [{ id: "shared", type: "team", writable: true }],
	}),
}));
mock.module("../items/open-item", () => ({
	useOpenItem: () => ({ openId: card.openId }),
}));
mock.module("../items/move-chooser", () => ({
	MoveChooser: ({ isOpen }: { isOpen: boolean }) =>
		isOpen ? <div data-testid="choose-team-vault" /> : null,
}));
let local = false;
let paired = false;
let team = false;
let historyFailed = false;
let baseShareUrl = "https://private.example/share/";
mock.module("../platform", () => ({
	useDesktopServer: () => local || paired,
	usePlatform: () => ({
		serverUrl: local ? "http://127.0.0.1:0" : "https://private.example",
	}),
}));
mock.module("../runtime/use-server-meta", () => ({
	useServerSendsMail: () => true,
}));
mock.module("../runtime/use-runtime-share-history", () => ({
	useRuntimeShareHistory: () => {
		const [retried, retry] = useState(false);
		const failed = historyFailed && !retried;
		return {
			links: [],
			baseShareUrl: failed ? undefined : baseShareUrl,
			failed,
			retry: () => retry(true),
		};
	},
}));
mock.module("../frame/leaving", () => ({
	useLoss: (loss: Loss | (() => Loss)) => {
		const now = typeof loss === "function" ? loss() : loss;
		warning = now?.text ?? "";
		asked(now?.title ?? null);
	},
	useLeave: () => (go: () => void) => go(),
}));
mock.module("./share-preview", () => ({
	SharePreview: ({ item, origin }: { item: Item; origin: string }) => (
		<span data-testid="preview" data-origin={origin}>
			{item.password}
		</span>
	),
}));
const { CreatedLinkProvider } = await import("./created-link");
const { ShareView } = await import("./share-view");

afterEach(() => {
	cleanup();
	createShare.mockReset();
	asked.mockClear();
	card = { view: "share", openId: "a" };
	more = {};
	offline = null;
	local = false;
	paired = false;
	team = false;
	historyFailed = false;
	baseShareUrl = "https://private.example/share/";
});

let more: Partial<Item> = {};
const item = (id: string) =>
	({
		id,
		accountId: "account",
		title: id,
		projection: { editGuard: { contentId: JSON.stringify(more) } },
		...more,
	}) as unknown as Item;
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

const askForPeople = (text: string) => {
	fireEvent.click(screen.getByRole("radio", { name: "share_certain_people" }));
	const field = screen.getByTestId("share-email");
	fireEvent.change(field, { target: { value: text } });
	return field;
};
/** For whom a link was asked for, one after the other. */
const askedFor = () =>
	createShare.mock.calls.map(
		([input]) =>
			(input as { draft: { allowedEmail?: string } }).draft.allowedEmail,
	);
const linkFor = (email: string) => link(`https://share.test/${email}#key`);
const madeLinks = () => screen.queryAllByTestId("created-link");

test("a certain person needs an address, and gets no link without one", async () => {
	createShare.mockImplementationOnce(async () =>
		link("https://share.test/a#b"),
	);
	render(page());
	const field = askForPeople("lisa@example");
	submit();
	expect(screen.getByRole("alert").textContent).toBe("form_problem_email");
	expect(createShare).not.toHaveBeenCalled();
	fireEvent.change(field, { target: { value: "Lisa@Example.org" } });
	submit();
	await act(async () => {});
	expect(shownLink()).toBe("https://share.test/a#b");
	expect(createShare.mock.calls[0]?.[0]).toMatchObject({
		draft: {
			accessMode: "email-restricted",
			allowedEmail: "lisa@example.org",
		},
	});
});

test("several people get one link each, and leaving names whoever's link is not copied", async () => {
	Object.assign(navigator, { clipboard: { writeText: async () => {} } });
	createShare.mockImplementation(async (input) =>
		linkFor(
			(input as { draft: { allowedEmail?: string } }).draft.allowedEmail ?? "",
		),
	);
	render(page());
	const field = askForPeople("lisa@example.org,");
	fireEvent.change(field, { target: { value: "tom@example.org" } });
	fireEvent.keyDown(field, { key: "Enter" });
	expect(createShare).not.toHaveBeenCalled();
	submit();
	await act(async () => {});
	expect(askedFor()).toEqual(["lisa@example.org", "tom@example.org"]);
	expect(madeLinks()).toHaveLength(2);
	expect(shownLink()).toBeUndefined();

	const copied: string[] = [];
	let isForbidden = true;
	Object.assign(navigator, {
		clipboard: {
			writeText: async (text: string) => {
				if (isForbidden) throw new Error("not allowed");
				copied.push(text);
			},
		},
	});
	const copyForTom = () =>
		act(async () =>
			fireEvent.click(
				screen.getByRole("button", { name: "share_copy_for tom@example.org" }),
			),
		);
	const people = () => warning.match(/\w+@example\.org/g);
	await copyForTom();
	expect(people()).toEqual(["lisa@example.org", "tom@example.org"]);
	isForbidden = false;
	await copyForTom();
	expect(copied).toEqual(["https://share.test/tom@example.org#key"]);
	expect(asked).toHaveBeenLastCalledWith("share_leave_many_title");
	expect(people()).toEqual(["lisa@example.org"]);
	await act(async () =>
		fireEvent.click(screen.getByTestId("share-copy-all-button")),
	);
	expect(asked).toHaveBeenLastCalledWith(null);
});

test("a written address does not go without a question, and none is left once there are links", async () => {
	Object.assign(navigator, { clipboard: { writeText: async () => {} } });
	createShare.mockImplementation(async () => linkFor("lisa@example.org"));
	render(page());
	expect(asked).toHaveBeenLastCalledWith(null);
	const field = askForPeople("lisa");
	expect(asked).toHaveBeenLastCalledWith("share_form_leave_title");
	fireEvent.change(field, { target: { value: "" } });
	expect(asked).toHaveBeenLastCalledWith(null);
	fireEvent.change(field, { target: { value: "lisa@example.org" } });
	fireEvent.keyDown(field, { key: "Enter" });
	expect(asked).toHaveBeenLastCalledWith("share_form_leave_title");
	submit();
	await act(async () => {});
	expect(asked).toHaveBeenLastCalledWith("share_leave_title");
	asked.mockClear();
	await act(async () =>
		fireEvent.click(screen.getByTestId("share-copy-button")),
	);
	expect(asked).not.toHaveBeenCalledWith("share_form_leave_title");
	expect(asked).toHaveBeenLastCalledWith(null);
});

test("a link that failed is made again, and none of the others", async () => {
	let isBroken = true;
	createShare.mockImplementation(async (input) => {
		const { allowedEmail: email = "" } = (
			input as { draft: { allowedEmail?: string } }
		).draft;
		if (email.startsWith("tom") && isBroken) throw new Error("no answer");
		return linkFor(email);
	});
	render(page());
	askForPeople("lisa@example.org tom@example.org mila@example.org,");
	submit();
	await act(async () => {});
	expect(screen.getAllByTestId("share-copy-button")).toHaveLength(2);
	isBroken = false;
	await act(async () =>
		fireEvent.click(screen.getByRole("button", { name: "share_again" })),
	);
	expect(screen.getAllByTestId("share-copy-button")).toHaveLength(3);
	expect(askedFor()).toEqual([
		"lisa@example.org",
		"tom@example.org",
		"mila@example.org",
		"tom@example.org",
	]);
});

test("nobody gets a link to something else than the preview shows, but a new share of what is there now", async () => {
	more = { password: "as shared" } as Partial<Item>;
	let isBroken = true;
	createShare.mockImplementation(async (input) => {
		const { allowedEmail: email = "" } = (
			input as { draft: { allowedEmail?: string } }
		).draft;
		if (email.startsWith("tom") && isBroken) throw new Error("no answer");
		return linkFor(email);
	});
	const { rerender } = render(page());
	askForPeople("lisa@example.org tom@example.org,");
	submit();
	await act(async () => {});
	isBroken = false;
	more = { password: "a new one" } as Partial<Item>;
	rerender(page());
	expect(screen.queryByRole("button", { name: "share_again" })).toBeNull();
	expect(madeLinks()[1]?.textContent).toContain("share_item_changed");

	fireEvent.click(screen.getByRole("button", { name: "share_anew" }));
	expect(askedFor()).toEqual(["lisa@example.org", "tom@example.org"]);
	submit();
	await act(async () => {});
	expect(askedFor().slice(2)).toEqual(["tom@example.org"]);
	expect(shownLink()).toBe("https://share.test/tom@example.org#key");
	expect(screen.getByTestId("preview").textContent).toBe("a new one");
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
	more = { category: "login", hasTotp: true } as Partial<Item>;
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
	more = { category: "totp", hasTotp: true } as Partial<Item>;
	render(page());
	expect(screen.queryByTestId("share-code")).toBeNull();
	expect(await sent()).toMatchObject({ includeOneTimeSecret: true });
});

test("without a connection nobody waits for a link that cannot come", () => {
	offline = { completeAt: "2026-12-24T10:12:00Z" };
	render(page());
	expect(screen.getByText("share_offline")).toBeTruthy();
	submit();
	expect(createShare).not.toHaveBeenCalled();
});

/** Answers that come when the test says so, for whichever Item. */
function slowLinks() {
	const arrive = new Map<string, (answer: object | Error) => void>();
	createShare.mockImplementation(
		(input) =>
			new Promise((resolve, reject) => {
				arrive.set((input as { itemId: string }).itemId, (answer) =>
					answer instanceof Error ? reject(answer) : resolve(answer),
				);
			}),
	);
	return (itemId: string, answer?: Error) =>
		act(async () =>
			arrive.get(itemId)?.(answer ?? link(`https://share.test/${itemId}#key`)),
		);
}

for (const order of ["ab", "ba"])
	test(`two links on their way do not push each other out, in the order ${order}`, async () => {
		const arrive = slowLinks();
		const { rerender } = render(page());
		const look = (openId: string) => {
			card = { view: "share", openId };
			rerender(page());
		};
		submit();
		look("b");
		submit();
		for (const id of order) await arrive(id);
		expect(shownLink()).toBe("https://share.test/b#key");
		look("a");
		expect(shownLink()).toBe("https://share.test/a#key");
	});

test("whoever comes back while a link is on its way cannot ask for a second one", async () => {
	const arrive = slowLinks();
	const { rerender } = render(page());
	submit();
	card = { view: undefined, openId: "a" };
	rerender(page());
	card = { view: "share", openId: "a" };
	rerender(page());
	submit();
	expect(createShare).toHaveBeenCalledTimes(1);
	await arrive("a");
	expect(shownLink()).toBe("https://share.test/a#key");
});

test("a link that fails elsewhere takes nothing away from the form that is open", async () => {
	const arrive = slowLinks();
	const { rerender } = render(page());
	submit();
	card = { view: "share", openId: "b" };
	rerender(page());
	askForPeople("lisa@exam");
	await arrive("a", new Error("no answer"));
	expect(screen.getByTestId<HTMLInputElement>("share-email").value).toBe(
		"lisa@exam",
	);
	expect(screen.queryByTestId("share-problem")).toBeNull();
});

test("the preview shows what is in the link, also after somebody has changed the Item", async () => {
	more = { password: "as shared" } as Partial<Item>;
	createShare.mockImplementationOnce(async () =>
		link("https://share.test/a#b"),
	);
	const { rerender } = render(page());
	submit();
	await act(async () => {});
	more = { password: "a new one" } as Partial<Item>;
	rerender(page());
	expect(screen.getByTestId("preview").textContent).toBe("as shared");
});

test("a paired computer follows the Desktop owner’s publication setting", () => {
	paired = true;
	baseShareUrl = "";
	const { rerender } = render(page());
	expect(screen.getByRole("status").textContent).toContain(
		"private_links_unavailable",
	);
	expect(screen.queryByTestId("share-create-button")).toBeNull();
	baseShareUrl = "https://share.example/share/";
	rerender(page());
	expect(screen.getByTestId("share-create-button")).toBeTruthy();
});

test("on this computer the explanation replaces creation until a share address is set", async () => {
	local = true;
	baseShareUrl = "";
	const { rerender } = render(page());
	expect(screen.getByRole("status").textContent).toContain(
		"outside_links_needed",
	);
	expect(screen.queryByTestId("share-create-button")).toBeNull();
	baseShareUrl = "https://share.example/share/";
	rerender(page());
	expect(
		screen.queryByRole("radio", { name: "share_certain_people" }),
	).toBeNull();
	expect(screen.getByTestId("share-create-button")).toBeTruthy();
	createShare.mockImplementationOnce(async () =>
		link("https://share.example:8443/share/synthetic#key"),
	);
	submit();
	await act(async () => {});
	expect(shownLink()).toBe("https://share.example:8443/share/synthetic#key");
	expect(screen.getByTestId("preview").dataset.origin).toBe(
		"https://share.example:8443",
	);
});

test("an administrator can turn off creation without hiding link history", () => {
	baseShareUrl = "";
	render(page());
	expect(screen.queryByTestId("share-create-button")).toBeNull();
	expect(screen.getByRole("status").textContent).toContain(
		"share_admin_disabled",
	);
});

test("a malformed share address leaves the result available without a preview", async () => {
	const made = "vault.example/share/synthetic#key";
	createShare.mockImplementationOnce(async () => link(made));
	render(page());
	submit();
	await act(async () => {});
	expect(shownLink()).toBe(made);
	expect(screen.queryByTestId("preview")).toBeNull();
	expect(screen.getByTestId("share-done-button")).toBeTruthy();
});

test("an Item saved before its first Sync can retry the failed history read in place", () => {
	local = true;
	historyFailed = true;
	render(page());
	expect(screen.queryByTestId("share-create-button")).toBeNull();
	fireEvent.click(screen.getByRole("button", { name: "try_again" }));
	expect(screen.getByTestId("share-create-button")).toBeTruthy();
	expect(createShare).not.toHaveBeenCalled();
});

test("sharing with the team still opens the Vault chooser when links are disabled", () => {
	team = true;
	baseShareUrl = "";
	render(page());
	fireEvent.click(screen.getByRole("button", { name: "share_with_team" }));
	expect(screen.getByTestId("choose-team-vault")).toBeTruthy();
	expect(screen.queryByTestId("share-create-button")).toBeNull();
	expect(createShare).not.toHaveBeenCalled();
});

test("an administrator turning off links while the form is open explains the refusal", async () => {
	createShare.mockImplementationOnce(async () => {
		throw new RuntimeRequestError("ACCESS_DENIED", "", {
			code: "SHARE_LINKS_DISABLED",
			status: 403,
			message: "",
			requestId: "request",
			retryAfterSeconds: null,
			retryable: false,
		});
	});
	render(page());
	submit();
	await act(async () => {});
	expect(screen.getByRole("alert").textContent).toBe("share_admin_disabled");
});
