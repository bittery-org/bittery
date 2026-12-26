/**
 * The list at a field. A content script says that somebody went into one, and a page of the Extension
 * in a frame shows what fits. The website learns that there is a list, and not what is in it.
 *
 * A website can put a frame with this page anywhere. It shows nothing without the id, which only the
 * content script gets and which counts for one tab and one list.
 */

import type {
	BiometricHardware,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import type { AppLink } from "./app-link";
import { readCode } from "./code-desk";
import { type FillDesk, wantedOf } from "./fill-desk";
import type { FillKind, FillWish, MadeWish } from "./fill-messages";
import {
	type Found,
	filtered,
	find,
	type ListKind,
	LONGEST,
	SHORTEST,
	type Wanted,
} from "./list-found";
import type {
	FromListFrame,
	FromListPage,
	ListContent,
	PageRatio,
	PointContent,
	PointStep,
	TakeMarked,
	ToListPage,
} from "./list-messages";
import type { Website } from "./passkey-desk";
import type { Question } from "./save-desk";
import { UNDO_FOR_MS } from "./save-desk";
import type { SaveContent, SaveFailed } from "./save-messages";
import type { OnlyValue } from "./shortcut-messages";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;
type Client = Pick<
	RuntimeClient,
	| "session"
	| "items"
	| "findLogins"
	| "makePassword"
	| "noteMadePassword"
	| "readTotpLink"
	| "setLoginCode"
>;

/** Until the list is off the page, so that it covers no code. */
const HIDDEN_AFTER_MS = 150;
/** As long as somebody may take to unlock and go on where they were. */
const BACK_FOR_MS = 2 * 60_000;
/** How long "Saved" stands there. */
const SAID_FOR_MS = 2_500;
const KINDS: readonly FillKind[] = ["login", "card", "person"];
const ONLY: readonly OnlyValue[] = ["userName", "password", "oneTimeCode"];

interface Shows extends Omit<Found, "content"> {
	content: ListContent | SaveContent | PointContent;
	/** What the page showed for one-time codes. */
	link?: string;
	/** Set while somebody shows the fields. */
	pointing?: ReturnType<FillDesk["pointing"]>;
	/** Set for the question whether to save something. */
	question?: Question;
}

export interface ListDesk {
	serveWebsite(port: Port, website: Website): void;
	serveFrame(port: Port, tabId: number): void;
}

export function createListDesk(
	client: Client,
	{
		allow,
		pointing,
		openWindow,
		closeWindow,
		listAgain,
		questionFor,
		takePicture,
		hint,
		activeAccount,
		app,
	}: {
		/** Lets the page ask for the values of this one Item. */
		allow: (wish: FillWish | MadeWish) => void;
		pointing: FillDesk["pointing"];
		openWindow: (tabId: number) => Promise<boolean>;
		closeWindow: () => void;
		/** Opens the list at the same field, if the page still has it. */
		listAgain: (tabId: number) => Promise<boolean>;
		questionFor: (tabId: number) => Question | undefined;
		/** What somebody sees of this page now. */
		takePicture: (tabId: number, origin: string) => Promise<string | null>;
		/** Says at the sign of Bittery whether the window has something to say about this page. */
		hint: (tabId: number, isThere: boolean) => void;
		/** The one that the small window shows. */
		activeAccount: () => string | null;
		app: Pick<
			AppLink,
			"unlock" | "noteUse" | "look" | "biometrics" | "settled"
		>;
	},
): ListDesk {
	interface Open extends Shows {
		id: string;
		kind?: ListKind;
		asked: Wanted;
		only?: OnlyValue;
		website: Website;
		page: Port;
		frame?: Port;
		isAnswered?: boolean;
		isBusy?: boolean;
		isMarked?: boolean;
		ratio?: PageRatio;
		height: number;
		timer?: ReturnType<typeof setTimeout>;
	}
	/** By their ids. */
	const lists = new Map<string, Open>();
	/** Each tab has one list and one question. A new one takes the place of the one before. */
	const sameAs = ({ website, question }: Open) =>
		[...lists.values()].find(
			(it) =>
				it.website.tabId === website.tabId &&
				(it.question === undefined) === (question === undefined),
		);

	const hinted = new Set<number>();
	const hintAt = (tabId: number, isThere: boolean) => {
		// The browser takes it away itself when the page goes.
		if (!hinted.delete(tabId) && !isThere) return;
		if (isThere) hinted.add(tabId);
		hint(tabId, isThere);
	};
	const findFor = async (
		{ origin, tabId }: Website,
		kind: ListKind,
		biometrics: BiometricHardware | null,
		wanted: Wanted,
		isGone: () => boolean,
	): Promise<Found | null> => {
		const found = await find(client, kind, origin, biometrics, wanted);
		if (kind === "login" && !isGone()) hintAt(tabId, found === "hint");
		return found === "hint" ? null : found;
	};

	const close = (list: Open, isFieldNext = false) => {
		if (!lists.delete(list.id)) return;
		list.pointing?.cancel();
		list.page.postMessage({ type: "close", isFieldNext } satisfies ToListPage);
		list.frame?.disconnect();
	};

	/** Where somebody was when they went to the window to unlock. */
	let cameFrom: { tabId: number; isList: boolean; until: number } | undefined;
	const goToWindow = async (list: Open) => {
		const { type } = list.content;
		const { tabId } = list.website;
		if (type === "locked" || type === "saveLocked") {
			const until = Date.now() + BACK_FOR_MS;
			cameFrom = { tabId, isList: type === "locked", until };
		}
		close(list);
		await openWindow(tabId);
	};
	const goBack = async () => {
		const from = cameFrom;
		cameFrom = undefined;
		if (!from || Date.now() > from.until) return;
		// A question comes back by itself, below the window.
		if (!from.isList || (await listAgain(from.tabId))) closeWindow();
	};

	/** The page only hears whether there is a marked row. */
	const showNow = (list: Open, content: Open["content"]) => {
		list.content = content;
		list.frame?.postMessage(content);
		const isMarked = content.type === "rows" && content.marked !== null;
		if (isMarked === (list.isMarked ?? false)) return;
		list.isMarked = isMarked;
		list.page.postMessage({ type: "marked", isMarked } satisfies ToListPage);
	};

	const act = async (list: Open, message: FromListFrame) => {
		const { origin, tabId } = list.website;
		switch (message.type) {
			case "height": {
				const height = Number(message.height) || 0;
				list.height = height;
				return list.page.postMessage({
					type: "height",
					height,
				} satisfies ToListPage);
			}
			case "choose": {
				const choice = list.choices[message.row];
				if (choice === undefined) return;
				app.noteUse();
				if (isLocked()) await app.settled();
				if (!lists.has(list.id)) return;
				// Of a card or a person only what the row says goes over.
				const { content, only: single } = list;
				const only =
					content.type === "rows" && content.kind !== "login"
						? content.gives
						: single && [single];
				allow({ ...choice, tabId, origin, isForeign: false, only });
				list.page.postMessage({ type: "fill" } satisfies ToListPage);
				return close(list);
			}
			case "makePassword": {
				if (list.content.type !== "newPassword" || list.isBusy) return;
				list.isBusy = true;
				try {
					const password = await makePassword(list.website, message);
					if (!lists.has(list.id)) return;
					allow({ tabId, origin, made: password });
					list.page.postMessage({ type: "fill" } satisfies ToListPage);
				} catch {
					// Without a note nobody would have it once the page is gone.
				}
				return close(list);
			}
			case "readCode": {
				const { targets, content } = list;
				if (!targets || content.type !== "code" || list.isBusy) return;
				list.isBusy = true;
				app.noteUse();
				const height = (height: number) =>
					list.page.postMessage({
						type: "height",
						height,
					} satisfies ToListPage);
				height(0);
				await new Promise((resolve) => setTimeout(resolve, HIDDEN_AFTER_MS));
				const code = await takePicture(tabId, origin)
					.then((picture) => readCode(client, picture, targets))
					.catch(() => null);
				list.isBusy = false;
				if (!lists.has(list.id)) return;
				list.link = code?.link;
				list.content = { ...content, step: code?.step ?? { type: "notFound" } };
				height(list.height);
				list.frame?.postMessage(list.content);
				return;
			}
			case "setUpCode": {
				const { link } = list;
				const target = list.targets?.[message.login];
				if (!link || !target || list.isBusy) return;
				list.isBusy = true;
				const { accountId, itemId } = target;
				try {
					await client.setLoginCode({ accountId, itemId, link });
				} catch {
					list.isBusy = false;
					list.frame?.postMessage({ type: "failed" } satisfies SaveFailed);
					return;
				}
				if (!lists.has(list.id)) return;
				// The website wants to see the first code at once.
				const only = ["oneTimeCode"] as const;
				allow({ tabId, origin, accountId, itemId, isForeign: false, only });
				list.page.postMessage({ type: "fill" } satisfies ToListPage);
				return close(list);
			}
			case "openWindow":
				return goToWindow(list);
			case "unlock": {
				if (await app.unlock()) return;
				return goToWindow(list);
			}
			case "answer": {
				const { question } = list;
				if (question === undefined || list.isBusy) return;
				list.isBusy = true;
				// What it was about is over now, and the way back is still there.
				const before = list.isAnswered;
				list.isAnswered = true;
				try {
					const next = await question.answer(message.answer);
					if (next === null) return close(list);
					list.frame?.postMessage(next);
					clearTimeout(list.timer);
					if (next.type === "saved")
						list.timer = setTimeout(() => close(list), UNDO_FOR_MS);
				} catch {
					list.isAnswered = before;
					list.frame?.postMessage({ type: "failed" } satisfies SaveFailed);
				} finally {
					list.isBusy = false;
				}
				return;
			}
			case "close":
				return close(list, true);
		}
	};

	/** Core notes it before the page gets it, so that nobody can be left without it. */
	const makePassword = async (
		{ origin }: Website,
		wish: { length: number; symbols: boolean },
	): Promise<string> => {
		const { accounts } = client.session().getSnapshot();
		const open = accounts.filter(({ access }) => access === "unlocked");
		const active = activeAccount();
		const account =
			open.find(({ accountId }) => accountId === active) ?? open[0];
		if (!account) throw new Error("Bittery is locked.");
		app.noteUse();
		const { password } = await client.makePassword({
			type: "characters",
			length: Math.min(Math.max(Math.trunc(wish.length), SHORTEST), LONGEST),
			digits: true,
			symbols: wish.symbols === true,
		});
		const { accountId } = account;
		await client.noteMadePassword({
			accountId,
			password,
			address: origin,
			waitsFor: null,
		});
		return password;
	};

	const isLocked = () => {
		const { state, accounts } = client.session().getSnapshot();
		return (
			state !== "loading" &&
			!accounts.some(({ access }) => access === "unlocked")
		);
	};
	/** A list goes with its Account. One that was locked shows what is in it as soon as it is open. */
	client.session().subscribe(() => {
		const { accounts } = client.session().getSnapshot();
		const open = accounts.filter(({ access }) => access === "unlocked");
		const isOpen = (it: { accountId: string }) =>
			open.some(({ accountId }) => accountId === it.accountId);
		for (const list of [...lists.values()])
			if (![...list.choices, ...(list.targets ?? [])].every(isOpen))
				close(list);
		if (open.length === 0) {
			for (const tabId of hinted) hintAt(tabId, false);
			return;
		}
		void goBack().catch(() => {});
		for (const list of lists.values()) {
			if (list.content.type !== "locked" || list.kind === undefined) continue;
			const { kind, website, asked } = list;
			list.kind = undefined;
			void findFor(website, kind, null, asked, () => !lists.has(list.id)).then(
				(found) => {
					if (found === null) return close(list, true);
					Object.assign(list, found);
					showNow(list, found.content);
				},
				() => close(list, true),
			);
		}
	});

	return {
		serveWebsite(port, website) {
			const { tabId, origin } = website;
			let mine: Open | undefined;
			let isGone = false;
			/** What somebody has written into the field meanwhile. */
			let text: string | undefined;
			let ratio: PageRatio | undefined;
			port.onDisconnect.addListener(() => {
				isGone = true;
				if (!mine || !lists.delete(mine.id)) return;
				mine.pointing?.cancel();
				mine.frame?.disconnect();
			});
			port.onMessage.addListener(async (message: FromListPage) => {
				if (message.type === "ratio") {
					ratio = { type: "ratio", ratio: Number(message.ratio) };
					if (mine) mine.ratio = ratio;
					mine?.frame?.postMessage(ratio);
					return;
				}
				if (message.type === "filter") {
					// It may still look for them.
					text = textFrom(message);
					const next = mine && filtered(mine, text);
					if (mine && next) showNow(mine, next);
					else if (mine) close(mine);
					return;
				}
				if (message.type === "take") {
					if (mine?.content.type === "rows" && mine.content.marked !== null)
						mine.frame?.postMessage({ type: "take" } satisfies TakeMarked);
					return;
				}
				if (mine !== undefined) {
					if (mine.content.type !== "point") return;
					const step = stepFrom(message);
					mine.content = { ...mine.content, step };
					mine.frame?.postMessage(mine.content);
					const { id } = mine;
					if (step === "done")
						setTimeout(() => {
							const list = lists.get(id);
							if (list) close(list);
						}, SAID_FOR_MS);
					return;
				}
				app.look();
				if (isLocked()) await app.settled();
				const asked = Object(message).kind;
				const kind =
					asked === "newPassword"
						? "newPassword"
						: KINDS.find((it) => it === asked);
				const wanted: Wanted = {
					longest: longestFrom(message),
					values: wantedOf(message),
					isCode: Object(message).isCode === true,
				};
				const question = questionFor(tabId);
				const shows = asked === "point" ? pointing(website) : undefined;
				const found: Shows | null = shows
					? {
							content: {
								type: "point",
								step: stepFrom(message),
								host: new URL(origin).host,
							},
							choices: [],
							pointing: shows,
						}
					: asked === "question" && question
						? { content: question.content, choices: [], question }
						: kind
							? await findFor(
									website,
									kind,
									app.biometrics(),
									wanted,
									() => isGone,
								).catch(() => null)
							: null;
				if (isGone) return;
				const content =
					found && text !== undefined ? filtered(found, text) : found?.content;
				if (!found || !content) return port.disconnect();
				const list: Open = {
					...found,
					content,
					kind,
					asked: wanted,
					only: ONLY.find((it) => it === Object(message).only),
					ratio,
					height: 0,
					id: crypto.randomUUID(),
					website,
					page: port,
				};
				const before = sameAs(list);
				if (before) close(before);
				mine = list;
				lists.set(list.id, list);
				list.question?.isOver.addEventListener("abort", () => {
					if (!list.isAnswered) close(list);
				});
				port.postMessage({ type: "show", id: mine.id } satisfies ToListPage);
				showNow(mine, content);
			});
		},
		serveFrame(port, tabId) {
			let mine: Open | undefined;
			port.onMessage.addListener((message: FromListFrame) => {
				if (mine) return void act(mine, message);
				const list =
					message.type === "hello" ? lists.get(message.id) : undefined;
				if (
					list === undefined ||
					list.frame !== undefined ||
					list.website.tabId !== tabId
				)
					return port.disconnect();
				mine = list;
				mine.frame = port;
				port.postMessage(mine.content);
				if (mine.ratio) port.postMessage(mine.ratio);
			});
			port.onDisconnect.addListener(() => {
				if (mine) close(mine);
			});
		},
	};
}

/** A page can say that a field takes less. One that it cuts off would lock somebody out. */
const longestFrom = (message: unknown): number => {
	const { longest } = Object(message);
	return Number.isInteger(longest) && longest > 0
		? Math.min(longest, LONGEST)
		: LONGEST;
};

const stepFrom = (message: unknown): PointStep => {
	const { step } = Object(message);
	return step === "password" || step === "done" ? step : "userName";
};

/** Far more than anybody writes to find something. */
const MOST_CHARACTERS = 200;

const textFrom = (message: unknown): string => {
	const { text } = Object(message);
	return typeof text === "string" ? text.slice(0, MOST_CHARACTERS) : "";
};
