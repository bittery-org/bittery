import type { Item } from "@bittery/app/for-extension";
import type { LoginsForPage, PageValue } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useEffect, useState } from "react";
import { hasEncryption } from "../lib/address";
import {
	FILL_IN,
	FILL_NEW,
	type FillKind,
	type FillWish,
	LOOK_FOR_FIELDS,
	type MadeWish,
	type OfferedValues,
	type PageFields,
	POINT_AT_FIELDS,
	type PointAtFields,
	type ToFillWindow,
} from "../runtime/fill-messages";
import {
	type FromServerWindow,
	SERVER_WINDOW_PORT,
	type ToServerWindow,
} from "../runtime/server-messages";
import { connectToRuntime, FILL_WINDOW_PORT } from "../runtime/wake";

/** The page below the window, with the Logins that belong to it. */
export interface PageBelow {
	documentId?: string;
	tabId: number;
	address: string;
	/** What there are fields for. */
	kinds: readonly FillKind[];
	values: OfferedValues;
	/** It has none for a login, but one that somebody can show. */
	unclear: PageFields["unclear"];
	takesNew: boolean;
	/** Without it Bittery suggests nothing. What stays on this computer needs none. */
	hasEncryption: boolean;
	/** The browser asks for the login of a server in a window of its own. Bittery can answer instead. */
	serverWaits: boolean;
	/** With its port, as the address bar shows it. */
	host: string;
	found: LoginsForPage;
}

const LOOK_AGAIN_MS = 400;

/** The Items that something can be filled in from, and what for. */
const KINDS: Partial<Record<Item["category"], FillKind>> = {
	login: "login",
	"credit-card": "card",
	identity: "person",
};

/** Whether the page has fields for this Item. Whether a Login belongs to the page is another question. */
export function hasFieldsFor(
	page: PageBelow | null,
	item: Pick<Item, "category" | "hasTotp">,
): boolean {
	const kind = KINDS[item.category];
	if (page === null || kind === undefined || !page.kinds.includes(kind))
		return false;
	if (kind === "login") {
		const values = page.values.login;
		const needsCode = values?.length === 1 && values[0] === "oneTimeCode";
		return !needsCode || item.hasTotp;
	}
	// Core hands out a card or a person only with encryption, whoever wants it.
	return page.hasEncryption;
}

/** What of a card or a person goes into the page. A login needs no words for that. */
export function givesTo(
	page: PageBelow | null,
	item: Item,
): readonly PageValue[] | undefined {
	const kind = KINDS[item.category];
	if (kind === undefined || kind === "login") return undefined;
	return page?.values[kind] ?? [];
}

/** `null` over a page that is no website, and until Core has answered. */
export function usePageBelow(items: unknown): PageBelow | null {
	const runtime = useRuntimeClient();
	const [page, setPage] = useState<PageBelow | null>(null);
	// biome-ignore lint/correctness/useExhaustiveDependencies: another Item may belong to the page
	useEffect(() => {
		let isCurrent = true;
		(async () => {
			const [tab] = await chrome.tabs.query({
				active: true,
				currentWindow: true,
			});
			const { id: tabId, url: address } = tab ?? {};
			if (!tabId || !address || !/^https?:/.test(address)) return;
			const frame = await chrome.webNavigation.getFrame({ tabId, frameId: 0 });
			if (
				!frame?.documentId ||
				frame.url !== address ||
				frame.documentLifecycle !== "active"
			)
				return;
			const found = await runtime.findLogins(address);
			const { host } = new URL(address);
			const serverWaits = await waitsForServer(tabId, address);
			// The page may still load, or show its form later.
			let before: string | undefined;
			while (isCurrent) {
				const answer = await askPage<PageFields>(
					tabId,
					LOOK_FOR_FIELDS,
					frame.documentId,
				);
				const fields = answer ?? {
					kinds: [],
					values: {},
					takesNew: false,
					unclear: null,
				};
				const isThere = fields.kinds.length > 0 || fields.takesNew;
				const now = JSON.stringify(fields);
				if (isCurrent && now !== before)
					setPage({
						tabId,
						documentId: frame.documentId,
						address,
						host,
						found,
						...fields,
						hasEncryption: hasEncryption(address),
						serverWaits,
					});
				if (isThere) return;
				before = now;
				await new Promise((resolve) => setTimeout(resolve, LOOK_AGAIN_MS));
			}
		})().catch(() => {});
		return () => {
			isCurrent = false;
		};
	}, [runtime, items]);
	return page;
}

export function openWebsite(address: string): void {
	const url = address.includes("://") ? address : `https://${address}`;
	void chrome.tabs.create({ url }).then(() => window.close());
}

/** Pages of the browser itself, and those that were open before Bittery came, do not answer. */
const askPage = <Answer>(
	tabId: number,
	message: string | PointAtFields,
	documentId?: string,
): Promise<Answer | undefined> =>
	chrome.tabs
		.sendMessage(tabId, message, documentId ? { documentId } : { frameId: 0 })
		.catch(() => undefined);

/** Whether something was filled in. The values never come through here. */
export async function fillIn(wish: FillWish | MadeWish): Promise<boolean> {
	const port = await connectToRuntime(FILL_WINDOW_PORT);
	return new Promise((resolve) => {
		port.onMessage.addListener((outcome: ToFillWindow) => {
			if (outcome === "ready")
				return void askPage(
					wish.tabId,
					"made" in wish ? FILL_NEW : FILL_IN,
					wish.documentId,
				);
			port.disconnect();
			resolve(outcome === "filled");
		});
		port.onDisconnect.addListener(() => resolve(false));
		port.postMessage(wish);
	});
}

/** Says one thing to the offscreen document, and waits for what it answers. */
async function askServers(message: FromServerWindow): Promise<ToServerWindow> {
	const port = await connectToRuntime(SERVER_WINDOW_PORT);
	try {
		return await new Promise<ToServerWindow>((resolve, reject) => {
			port.onMessage.addListener(resolve);
			port.onDisconnect.addListener(() => reject(new Error("Nobody answers.")));
			port.postMessage(message);
		});
	} finally {
		port.disconnect();
	}
}

async function waitsForServer(
	tabId: number,
	address: string,
): Promise<boolean> {
	const answer = await askServers({ type: "look" });
	const { origin } = new URL(address);
	return (
		answer.type === "waiting" &&
		answer.tabs.some((it) => it.tabId === tabId && it.origin === origin)
	);
}

/** Loads the page again. The server then asks again, and gets this Login. */
export async function signInAtServer(
	{ tabId, address }: PageBelow,
	{ accountId, id: itemId }: Item,
): Promise<void> {
	const { origin } = new URL(address);
	await askServers({ type: "expect", tabId, origin, accountId, itemId });
	await chrome.tabs.update(tabId, { url: address });
	window.close();
}

/** Somebody shows the fields for this Login, and then it goes into them. The window closes meanwhile. */
export async function pointAtFields(
	wish: FillWish,
	values: PointAtFields["values"],
): Promise<void> {
	const port = await connectToRuntime(FILL_WINDOW_PORT);
	await new Promise<void>((resolve, reject) => {
		port.onMessage.addListener(() => resolve());
		port.onDisconnect.addListener(() => reject(new Error("Nobody answers.")));
		port.postMessage({ ...wish, points: true } satisfies FillWish);
	});
	const isThere = await askPage<true>(
		wish.tabId,
		{
			type: POINT_AT_FIELDS,
			values,
		},
		wish.documentId,
	);
	if (!isThere) throw new Error("The page does not answer.");
}
