/**
 * Brings a Login from the small window into a page. The window only names it. The page gets the values
 * over its own Port, and Core looks at the address that the browser gives that Port.
 */

import type { PageValue, RuntimeClient } from "@bittery/client-runtime/client";
import {
	type FillWish,
	type FromFillPage,
	KIND_OF,
	type MadeWish,
	type ToFillPage,
	type ToFillWindow,
} from "./fill-messages";
import type { Website } from "./page";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;

/** So that a message of a page cannot name anything else. */
const VALUES = Object.keys(KIND_OF) as PageValue[];
/** The page answers at once, or it never will. */
const PAGE_ANSWERS_MS = 3_000;
/** As long as somebody may take to find the fields. */
const POINTS_FOR_MS = 2 * 60_000;
const LOOK_EVERY_MS = 500;
/** Core has the same limit, and its own counts. After it nobody has to look any more. */
const STEPS_FOR_MS = 3 * 60_000;

export function wantedOf(message: unknown): PageValue[] {
	const asked: unknown = Object(message).values;
	return VALUES.filter(
		(value) => Array.isArray(asked) && asked.includes(value),
	);
}

export interface FillDesk {
	serveWindow(port: Port): void;
	serveWebsite(port: Port, website: Website): void;
	/** For a choice that was not made in the window. */
	allow(wish: FillWish | MadeWish): void;
	/** Whether somebody shows the fields of this page now. */
	pointing(website: Website): { accountId: string; cancel(): void } | undefined;
}

export function createFillDesk(
	client: Pick<RuntimeClient, "fillIn" | "fillInNext">,
	/** Asks the page in a tab for its next step, and says where the tab is. `null` while nobody knows. */
	lookAtNext: (tabId: number) => Promise<{ address: string } | null>,
	{
		pageAnswersMs = PAGE_ANSWERS_MS,
		lookEveryMs = LOOK_EVERY_MS,
		stepsForMs = STEPS_FOR_MS,
	} = {},
): FillDesk {
	type Open = (FillWish | MadeWish) & {
		tell(outcome: ToFillWindow): void;
	};
	let open: Open | undefined;
	/** The tabs where more of a Login may come, each with its latest choice. */
	const steps = new Map<number, symbol>();

	const watch = async (tabId: number, first: string) => {
		const mine = Symbol();
		steps.set(tabId, mine);
		const until = Date.now() + stepsForMs;
		let origin = first;
		while (steps.get(tabId) === mine && Date.now() < until) {
			await new Promise((resolve) => setTimeout(resolve, lookEveryMs));
			if (steps.get(tabId) !== mine) return;
			const tab = await lookAtNext(tabId).catch(() => null);
			const now = tab && URL.parse(tab.address)?.origin;
			if (!now || now === origin) continue;
			// Core decides whether it goes on there, also when the page has no field.
			origin = now;
			await next(tabId, now, [], null).catch(() => {});
		}
		if (steps.get(tabId) === mine) steps.delete(tabId);
	};
	const next = async (
		tabId: number,
		origin: string,
		wanted: PageValue[],
		userName: string | null,
	) => {
		const place = String(tabId);
		const filled = await client
			.fillInNext({ place, address: origin, wanted, userName })
			.catch(() => ({ values: [], hasMore: false }));
		if (!filled.hasMore) steps.delete(tabId);
		return filled.values;
	};
	const allow = (wish: FillWish | MadeWish) => {
		const mine: Open = { ...wish, tell: () => forget() };
		const forget = () => {
			if (open === mine) open = undefined;
		};
		setTimeout(
			forget,
			"points" in wish && wish.points ? POINTS_FOR_MS : pageAnswersMs,
		);
		open = mine;
	};

	return {
		allow,
		pointing({ origin, tabId }) {
			const mine = open;
			if (!mine || !("points" in mine) || !mine.points) return;
			if (mine.tabId !== tabId || mine.origin !== origin) return;
			const { accountId } = mine;
			return { accountId, cancel: () => mine.tell("nothing") };
		},
		serveWindow(port) {
			let mine: Open | undefined;
			const forget = () => {
				if (open === mine) open = undefined;
			};
			port.onMessage.addListener((wish: FillWish | MadeWish) => {
				if ("points" in wish && wish.points) {
					// The window closes with the first click into the page. A choice from before is over.
					steps.delete(wish.tabId);
					allow(wish);
					return port.postMessage("ready" satisfies ToFillWindow);
				}
				const tell = (outcome: ToFillWindow) => {
					clearTimeout(timer);
					forget();
					port.postMessage(outcome);
				};
				const timer = setTimeout(() => tell("nothing"), pageAnswersMs);
				mine = { ...wish, tell };
				open = mine;
				port.postMessage("ready" satisfies ToFillWindow);
			});
			port.onDisconnect.addListener(forget);
		},
		serveWebsite(port, website) {
			const { origin, tabId, documentId, url } = website;
			const wish = open;
			if (wish?.tabId !== tabId) {
				// Nobody chose anything for this page, or for one before it.
				if (!steps.has(tabId)) return port.disconnect();
				port.onMessage.addListener(async (message: FromFillPage) => {
					if (Object(message).type !== "next") return port.disconnect();
					const { userName } = Object(message);
					const values = await next(
						tabId,
						origin,
						wantedOf(message),
						typeof userName === "string" ? userName : null,
					);
					if (values.length > 0) port.postMessage(values satisfies ToFillPage);
					else port.disconnect();
				});
				return;
			}
			// One choice fills in one page once.
			open = undefined;
			if (
				wish.origin !== origin ||
				(wish.documentId !== undefined && wish.documentId !== documentId) ||
				(wish.url !== undefined && wish.url !== url)
			) {
				port.disconnect();
				return wish.tell("nothing");
			}
			let used = false;
			const cancelled = new AbortController();
			port.onDisconnect.addListener(() => {
				cancelled.abort();
				wish.tell("nothing");
			});
			port.onMessage.addListener(async (message: FromFillPage) => {
				if (Object(message).type === "done") return wish.tell("filled");
				if (used) return port.disconnect();
				used = true;
				if ("made" in wish) {
					const { values }: { values?: unknown } = Object(message);
					if (Array.isArray(values) && values.includes("newPassword"))
						return port.postMessage([
							{ value: "newPassword", text: wish.made },
						] satisfies ToFillPage);
					port.disconnect();
					return wish.tell("nothing");
				}
				const { only } = wish;
				// Of a card or a person nothing goes over that nobody has named.
				const wanted = wantedOf(message).filter((value) =>
					only ? only.includes(value) : KIND_OF[value] === "login",
				);
				try {
					if (wanted.length === 0) throw new Error("There is no field.");
					const { accountId, itemId, isForeign } = wish;
					const address = origin;
					const { values, hasMore } = await client.fillIn(
						{
							accountId,
							itemId,
							isForeign,
							address,
							wanted,
							place: only ? null : String(tabId),
							...(documentId && { website, guard: wish.guard }),
						},
						{ signal: cancelled.signal },
					);
					if (cancelled.signal.aborted) return;
					if (values.length === 0) throw new Error("It has nothing for them.");
					port.postMessage(values satisfies ToFillPage);
					// The rest of a Login comes by itself, on the pages after this one.
					if (hasMore) void watch(tabId, origin);
					else steps.delete(tabId);
				} catch {
					port.disconnect();
					wish.tell("nothing");
				}
			});
		},
	};
}
