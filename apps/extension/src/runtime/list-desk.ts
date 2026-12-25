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
import type { AppLink } from "./app-link";
import { type CodeTarget, readCode, targetsFor } from "./code-desk";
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
	ToListPage,
} from "./list-messages";
import type { Website } from "./passkey-desk";
import type { Question } from "./save-desk";
import { UNDO_FOR_MS } from "./save-desk";
import type { SaveContent, SaveFailed } from "./save-messages";
import type { OnlyValue } from "./shortcut-messages";
import { ready } from "./store";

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
	choices: Choice[];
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
	/** A list that was locked shows what is in it as soon as it is open. */
	client.session().subscribe(() => {
		const { accounts } = client.session().getSnapshot();
		if (!accounts.some(({ access }) => access === "unlocked")) return;
		void goBack().catch(() => {});
		for (const list of lists.values()) {
			if (list.content.type !== "locked" || list.kind === undefined) continue;
			const { kind, website, asked } = list;
			list.kind = undefined;
			void find(client, kind, website.origin, null, asked).then(
				(found) => {
					if (found === null) return close(list, true);
					Object.assign(list, found);
					list.frame?.postMessage(found.content);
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
			port.onDisconnect.addListener(() => {
				isGone = true;
				if (!mine || !lists.delete(mine.id)) return;
				mine.pointing?.cancel();
				mine.frame?.disconnect();
			});
			port.onMessage.addListener(async (message: FromListPage) => {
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
							? await find(
									client,
									kind,
									origin,
									app.biometrics(),
									wanted,
								).catch(() => null)
							: null;
				if (isGone) return;
				if (found === null) return port.disconnect();
				const list: Open = {
					...found,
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

/** `null` when there is nothing to say at this field. */
async function find(
	client: Client,
	kind: ListKind,
	origin: string,
	biometrics: BiometricHardware | null,
	{ longest, values, isCode }: Wanted,
): Promise<Found | null> {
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
	const rowOf = (
		accountId: string,
		vaultId: string,
		title: string,
		note: string,
		losesEncryption = false,
	): ListRow => {
		const vault = vaultOf(accountId, vaultId);
		return {
			title,
			note: [note, vault?.name].filter(Boolean).join(" · "),
			vault: {
				color: vault?.color ?? "neutral",
				icon: vault?.icon ?? null,
				imageUrl: vault?.imageUrl ?? null,
			},
			losesEncryption,
		};
	};

	if (kind === "login") {
		const { logins, similar, sameHost } = await client.findLogins(origin);
		if (logins.length === 0)
			// Which one it could be is said in the window, with both addresses.
			return similar || sameHost?.length
				? {
						content: {
							type: "similar",
							isSuspicious: similar?.isSuspicious ?? false,
						},
						choices: [],
					}
				: null;
		const targets =
			isCode && hasEncryption(origin) ? await targetsFor(client, logins) : [];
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
		const first = logins.slice(0, MOST_ROWS);
		const hasTwins = new Set(first.map(({ title }) => title)).size > 1;
		return {
			choices: first.map(({ accountId, itemId }) => ({ accountId, itemId })),
			content: {
				type: "rows",
				kind,
				gives: [],
				rows: first.map((it) =>
					rowOf(
						it.accountId,
						it.vaultId,
						it.userName || it.title,
						hasTwins && it.userName ? it.title : "",
						it.losesEncryption,
					),
				),
			},
		};
	}
	// Core refuses them there, whoever chooses.
	if (!hasEncryption(origin)) return null;
	const gives = values.filter((it) => KIND_OF[it] === kind);
	if (gives.length === 0) return null;
	const category = kind === "card" ? "credit-card" : "identity";
	const rows = [...shown].flatMap(([accountId, items]) =>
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
				return [
					{
						usedAt,
						choice: { accountId, itemId },
						row: rowOf(accountId, vaultId, title, note),
					},
				];
			}),
	);
	if (rows.length === 0) return null;
	const first = rows
		.sort((a, b) => b.usedAt.localeCompare(a.usedAt))
		.slice(0, MOST_ROWS);
	return {
		choices: first.map(({ choice }) => choice),
		content: { type: "rows", kind, gives, rows: first.map(({ row }) => row) },
	};
}

export function hasEncryption(origin: string): boolean {
	const { protocol, hostname } = new URL(origin);
	return (
		protocol === "https:" ||
		hostname === "localhost" ||
		hostname.endsWith(".localhost")
	);
}
