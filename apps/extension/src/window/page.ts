import type { LoginsForPage } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useEffect, useState } from "react";
import {
	FILL_IN,
	type FillWish,
	LOOK_FOR_FIELDS,
	type ToFillWindow,
} from "../runtime/fill-messages";
import { connectToRuntime, FILL_WINDOW_PORT } from "../runtime/wake";

/** The page below the window, with the Logins that belong to it. */
export interface PageBelow {
	tabId: number;
	address: string;
	/** Whether there is a field that a Login belongs into. */
	hasFields: boolean;
	/** With its port, as the address bar shows it. */
	host: string;
	found: LoginsForPage;
}

const LOOK_AGAIN_MS = 400;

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
			const found = await runtime.findLogins(address);
			const { host } = new URL(address);
			let hasFields = false;
			// The page may still load, or show its form later.
			for (let isFirst = true; isCurrent; isFirst = false) {
				hasFields = await askPage(tabId, LOOK_FOR_FIELDS);
				if (isCurrent && (isFirst || hasFields))
					setPage({ tabId, address, host, found, hasFields });
				if (hasFields) return;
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
const askPage = (tabId: number, message: string): Promise<boolean> =>
	chrome.tabs.sendMessage(tabId, message, { frameId: 0 }).then(
		(answer) => answer === true,
		() => false,
	);

/** Whether something was filled in. The values never come through here. */
export async function fillIn(wish: FillWish): Promise<boolean> {
	const port = await connectToRuntime(FILL_WINDOW_PORT);
	return new Promise((resolve) => {
		port.onMessage.addListener((outcome: ToFillWindow) => {
			if (outcome === "ready") return void askPage(wish.tabId, FILL_IN);
			port.disconnect();
			resolve(outcome === "filled");
		});
		port.onDisconnect.addListener(() => resolve(false));
		port.postMessage(wish);
	});
}

export function hostOf(address: string): string {
	try {
		return new URL(address.includes("://") ? address : `https://${address}`)
			.hostname;
	} catch {
		return address;
	}
}
