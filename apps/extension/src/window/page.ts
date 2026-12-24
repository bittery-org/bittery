import type { LoginsForPage } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useEffect, useState } from "react";

/** The page below the window, with the Logins that belong to it. */
export interface PageBelow {
	/** With its port, as the address bar shows it. */
	host: string;
	found: LoginsForPage;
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
			if (!tab?.url || !/^https?:/.test(tab.url)) return;
			const found = await runtime.findLogins(tab.url);
			if (isCurrent) setPage({ host: new URL(tab.url).host, found });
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
