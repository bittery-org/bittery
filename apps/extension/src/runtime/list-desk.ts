/**
 * The list at a field. A content script says that somebody went into one, and a page of the Extension
 * in a frame shows what fits. The website learns that there is a list, and not what is in it.
 *
 * A website can put a frame with this page anywhere. It shows nothing without the id, which only the
 * content script gets and which counts for one tab and one list.
 */

import type {
	BiometricHardware,
	PageValue,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import { hostOf } from "../lib/host-of";
import type { AppLink } from "./app-link";
import { type CodeTarget, readCode, targetsFor, withCodes } from "./code-desk";
import { type FillDesk, wantedOf } from "./fill-desk";
import {
	type FillKind,
	type FillWish,
	KIND_OF,
	type MadeWish,
} from "./fill-messages";
import type {
	FromListFrame,
	FromListPage,
	ListContent,
	ListRow,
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
import { ready } from "./store";
import { whoseOf } from "./whose";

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

const MOST_ROWS = 20;
/** Until the list is off the page, so that it covers no code. */
const HIDDEN_AFTER_MS = 150;
/** As long as somebody may take to unlock and go on where they were. */
const BACK_FOR_MS = 2 * 60_000;
/** How long "Saved" stands there. */
const SAID_FOR_MS = 2_500;
const KINDS: readonly FillKind[] = ["login", "card", "person"];
const ONLY: readonly OnlyValue[] = ["userName", "password", "oneTimeCode"];
/** As long as anywhere in Bittery, and what Core can make. */
const USUAL_LENGTH = 16;
const SHORTEST = 8;
const LONGEST = 40;

type ListKind = FillKind | "newPassword";

/** What the page says about the field. */
interface Wanted {
	/** The most characters of a new password. */
	longest: number;
	values: PageValue[];
	/** It takes a one-time code. */
	isCode: boolean;
}

interface Choice {
	accountId: string;
	itemId: string;
}

interface Found {
	content: ListContent | SaveContent | PointContent;
	/** One for each of `all`. */
	choices: Choice[];
	/** Every row, with what somebody can write to find it. */
	all?: { row: ListRow; words: string }[];
	/** Logins that may get one-time codes. */
	targets?: CodeTarget[];
	/** What the page showed for that. */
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
	interface Open extends Found {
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
			port.onDisconnect.addListener(() => {
				isGone = true;
				if (!mine || !lists.delete(mine.id)) return;
				mine.pointing?.cancel();
				mine.frame?.disconnect();
			});
			port.onMessage.addListener(async (message: FromListPage) => {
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
				const found: Found | null = shows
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

/** Without marks and capitals, so that "muller" finds "Müller". */
const plain = (text: string) =>
	text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/**
 * Only what fits stays there, and without a hit nothing does. The page sees whether the list is there, so
 * it is only for logins, which belong to this page.
 */
function filtered({ all, content }: Found, text: string) {
	if (content.type !== "rows" || content.kind !== "login" || !all) return null;
	const rows = rowsFor(all, text);
	return rows.length > 0 ? { ...content, rows, marked: null } : null;
}

function rowsFor(all: NonNullable<Found["all"]>, text: string): ListRow[] {
	const wanted = plain(text).split(/\s+/).filter(Boolean);
	return all
		.filter(({ words }) => wanted.every((word) => words.includes(word)))
		.slice(0, MOST_ROWS)
		.map(({ row }) => row);
}

/**
 * `null` when there is nothing to say at this field. With `"hint"` there is something that only the person
 * may hear: a page chooses its own name, and would learn from it where somebody has a login.
 */
async function find(
	client: Client,
	kind: ListKind,
	origin: string,
	biometrics: BiometricHardware | null,
	{ longest, values, isCode }: Wanted,
): Promise<Found | "hint" | null> {
	// Whoever makes one there would send it for everybody to read.
	if (kind === "newPassword" && !hasEncryption(origin)) return null;
	const accounts = await ready(client.session(), (it) =>
		it.state === "loading" ? undefined : it.accounts,
	);
	const open = accounts.filter(({ access }) => access === "unlocked");
	if (open.length === 0)
		return accounts.some(({ access }) => access === "locked")
			? { content: { type: "locked", biometrics }, choices: [] }
			: null;
	if (kind === "newPassword") {
		if (longest < SHORTEST) return null;
		const length = Math.min(USUAL_LENGTH, longest);
		return { content: { type: "newPassword", length, longest }, choices: [] };
	}
	const shown = new Map(
		await Promise.all(
			open.map(
				async ({ accountId }) =>
					[
						accountId,
						await ready(client.items(accountId), (it) =>
							it.state === "ready"
								? it.value
								: it.state === "failed"
									? null
									: undefined,
						),
					] as const,
			),
		),
	);
	const vaultOf = (accountId: string, vaultId: string) => {
		const vaults = shown.get(accountId)?.vaults ?? [];
		return vaults.find((vault) => vault.vaultId === vaultId);
	};
	interface Entry extends Choice {
		vaultId: string;
		title: string;
		note: string;
		losesEncryption?: boolean;
		/** Only of a login: it was saved for this page, and not for another one of the same website. */
		isExact?: boolean;
	}
	const listOf = (
		kind: FillKind,
		gives: PageValue[],
		entries: readonly Entry[],
	): Found => {
		const nameOf = (it: Entry) => vaultOf(it.accountId, it.vaultId)?.name ?? "";
		const whose = whoseOf(accounts, entries, (it) =>
			JSON.stringify([it.title, it.note, nameOf(it)]),
		);
		const all = entries.map((it, at) => {
			const vault = vaultOf(it.accountId, it.vaultId);
			const note = [it.note, vault?.name, whose[at]].filter(Boolean);
			const row: ListRow = {
				at,
				title: it.title,
				note: note.join(" · "),
				vault: {
					color: vault?.color ?? "neutral",
					icon: vault?.icon ?? null,
					imageUrl: vault?.imageUrl ?? null,
				},
				losesEncryption: it.losesEncryption ?? false,
			};
			return { row, words: plain(`${row.title} ${row.note}`) };
		});
		return {
			all,
			choices: entries.map(({ accountId, itemId }) => ({ accountId, itemId })),
			content: {
				type: "rows",
				kind,
				gives,
				// Of anything else somebody has to read first what it is.
				marked: entries[0]?.isExact ? 0 : null,
				rows: rowsFor(all, ""),
			},
		};
	};

	if (kind === "login") {
		const found = await client.findLogins(origin);
		const { similar, sameHost } = found;
		// Where a page wants nothing but a code, the others have nothing for it.
		const logins = isCode
			? await withCodes(client, found.logins)
			: found.logins;
		const targets =
			isCode && hasEncryption(origin)
				? await targetsFor(client, found.logins)
				: [];
		if (targets.length > 0)
			return {
				content: {
					type: "code",
					host: new URL(origin).host,
					logins: targets.map(
						({ accountId: _, itemId: __, ...login }) => login,
					),
					step: { type: "offer" },
				},
				choices: [],
				targets,
			};
		if (logins.length === 0) return similar || sameHost?.length ? "hint" : null;
		const hasTwins = new Set(logins.map(({ title }) => title)).size > 1;
		return listOf(
			kind,
			[],
			logins.map((it) => ({
				...it,
				title: it.userName || it.title,
				note: [
					!it.isExact && hostOf(it.address),
					hasTwins && it.userName && it.title,
				]
					.filter(Boolean)
					.join(" · "),
			})),
		);
	}
	// Core refuses them there, whoever chooses.
	if (!hasEncryption(origin)) return null;
	const gives = values.filter((it) => KIND_OF[it] === kind);
	if (gives.length === 0) return null;
	const category = kind === "card" ? "credit-card" : "identity";
	const entries = [...shown].flatMap(([accountId, items]) =>
		(items?.items ?? [])
			.filter((it) => !it.deletedAt && !it.unsaved)
			.flatMap(({ itemId, vaultId, data }) => {
				if (data.category !== category) return [];
				const { title } = data.data;
				const note =
					data.category === "credit-card"
						? `•••• ${data.data.cardNumber?.slice(-4) ?? ""}`
						: data.category === "identity"
							? (data.data.addresses?.[0]?.street ?? "")
							: "";
				const usedAt = items?.lastUsed.items[itemId] ?? "";
				return [{ accountId, itemId, vaultId, title, note, usedAt }];
			}),
	);
	if (entries.length === 0) return null;
	return listOf(
		kind,
		gives,
		entries.sort((a, b) => b.usedAt.localeCompare(a.usedAt)),
	);
}

export function hasEncryption(origin: string): boolean {
	const { protocol, hostname } = new URL(origin);
	return (
		protocol === "https:" ||
		hostname === "localhost" ||
		hostname.endsWith(".localhost")
	);
}
